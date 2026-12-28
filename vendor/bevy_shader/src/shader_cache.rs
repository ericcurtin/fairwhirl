// SPDX-License-Identifier: MIT OR Apache-2.0
use crate::{cost, finished, shader::*};
use alloc::borrow::Cow;
use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use bevy_asset::AssetId;
use bevy_platform::collections::{hash_map::EntryRef, HashMap, HashSet};
use core::hash::Hash;
use std::{
    path::PathBuf,
    sync::{mpsc, Mutex, OnceLock},
};
use thiserror::Error;
use tracing::debug;
use tracing::warn;

pub(crate) fn wesl_module_path(import_path: &ShaderImport) -> Option<wesl::syntax::ModulePath> {
    match import_path {
        ShaderImport::Custom(name) => {
            let mut segments = name.split("::");
            let package = segments.next().filter(|s| !s.is_empty())?;
            let components = segments
                .map(|s| (!s.is_empty()).then(|| s.to_string()))
                .collect::<Option<Vec<_>>>()?;
            Some(wesl::syntax::ModulePath {
                origin: wesl::syntax::PathOrigin::Package(package.to_string()),
                components,
            })
        }
        // `ModulePath::from_path` would strip anything after a `.` as an extension.
        ShaderImport::AssetPath(path) => {
            let components: Vec<String> = path
                .split('/')
                .filter(|component| !component.is_empty())
                .map(str::to_string)
                .collect();
            (!components.is_empty()).then_some(wesl::syntax::ModulePath {
                origin: wesl::syntax::PathOrigin::Absolute,
                components,
            })
        }
    }
}

fn is_module_not_found(error: &wesl::Error) -> bool {
    match error {
        wesl::Error::ResolveError(wesl::error::ResolveError::ModuleNotFound(..))
        | wesl::Error::ImportError(wesl::error::ImportError::ResolveError(
            wesl::error::ResolveError::ModuleNotFound(..),
        )) => true,
        wesl::Error::Error(diagnostic) => is_module_not_found(&diagnostic.error),
        _ => false,
    }
}

/// Fully composed source code of a shader module, with all shader defs applied.
///
/// This is roughly equivalent to [`wgpu::ShaderSource`](https://docs.rs/wgpu/latest/wgpu/enum.ShaderSource.html),
/// but with less variants and more concrete types instead of [`Cow`].
///
/// This source will be parsed and validated by the renderer.
///
/// Any necessary shader translation (e.g. from WGSL to SPIR-V or vice versa)
/// must be done internally by the renderer.
#[derive(Clone, Debug)]
pub enum ShaderCacheSource<'a> {
    /// SPIR-V module represented as a slice of words.
    SpirV(&'a [u8]),
    /// WGSL module as a string slice.
    Wgsl(String),
    /// The function in a stage from a [`finished::Pack`], and its SPIR-V.
    Finished(&'a str, &'a [u8]),
}

/// An id of a pipeline, typically in the [`PipelineCache`](https://docs.rs/bevy/latest/bevy/render/render_resource/struct.PipelineCache.html)
/// Typically corresponds to a unique combination of [`Shader`] and [`ShaderDefVal`]s.
pub type CachedPipelineId = usize;

struct ShaderData<ShaderModule> {
    pipelines: HashSet<CachedPipelineId>,
    processed_shaders: HashMap<Box<[ShaderDefVal]>, Arc<ShaderModule>>,
    resolved_imports: HashMap<ShaderImport, AssetId<Shader>>,
    dependents: HashSet<AssetId<Shader>>,
}

impl<T> Default for ShaderData<T> {
    fn default() -> Self {
        Self {
            pipelines: Default::default(),
            processed_shaders: Default::default(),
            resolved_imports: Default::default(),
            dependents: Default::default(),
        }
    }
}

/// A cache for shaders and shader imports, with asset state-tracking for
/// waiting to load shaders until all imports are resolved.
///
/// Note that the `RenderDevice` generic parameter is a means by which
/// to avoid a cyclic dependency with `bevy_render`, while also permitting
/// alternative rendering implementations. The actual processing of the
/// shader source into a usable compiled module is left to the renderer.
pub struct ShaderCache<ShaderModule, RenderDevice> {
    device: RenderDevice,
    data: HashMap<AssetId<Shader>, ShaderData<ShaderModule>>,
    load_module: fn(
        &RenderDevice,
        ShaderCacheSource,
        &ValidateShader,
    ) -> Result<ShaderModule, ShaderCacheError>,
    module_path_to_asset_id: HashMap<wesl::syntax::ModulePath, AssetId<Shader>>,
    shaders: HashMap<AssetId<Shader>, Arc<Shader>>,
    jobs: HashMap<(AssetId<Shader>, Box<[ShaderDefVal]>), Slot>,
    import_path_shaders: HashMap<ShaderImport, AssetId<Shader>>,
    waiting_on_import: HashMap<ShaderImport, Vec<AssetId<Shader>>>,
    finished: HashMap<finished::Key, (Arc<ShaderModule>, String)>,
    words: HashMap<AssetId<Shader>, Words>,
}

/// What stands in a source.
struct Words {
    /// Path and text as one number.
    digest: u128,
    /// Words that can be a definition.
    names: HashSet<String>,
    /// Modules that are used by their full path, without an import.
    paths: Vec<ShaderImport>,
}

impl Words {
    fn new(shader: &Shader) -> Self {
        let text = match &shader.source {
            Source::Wesl(text) => text.as_ref(),
            _ => "",
        };
        let (mut names, mut paths) = (HashSet::new(), Vec::new());
        let own = match &shader.import_path {
            ShaderImport::Custom(path) => path.split("::").next().unwrap_or_default(),
            ShaderImport::AssetPath(_) => "package",
        };
        let code = text
            .lines()
            .map(|l| l.split_once("//").map_or(l, |(code, _)| code));
        for word in
            code.flat_map(|l| l.split(|c: char| !c.is_alphanumeric() && c != '_' && c != ':'))
        {
            // `a::b::c` may be the module `a::b::c` or something in `a::b`.
            let ends = word.match_indices("::").map(|(i, _)| i);
            for end in ends
                .skip(1)
                .chain([word.len()])
                .filter(|_| word.contains("::"))
            {
                let path = match word[..end].strip_prefix("package::") {
                    Some(path) => alloc::format!("{own}::{path}"),
                    None => word[..end].to_string(),
                };
                let path = ShaderImport::Custom(path);
                if !paths.contains(&path) {
                    paths.push(path);
                }
            }
            names.extend(
                word.split(':')
                    .filter(|w| w.starts_with(|c: char| c.is_ascii_uppercase()))
                    .map(str::to_string),
            );
        }
        Self {
            digest: finished::digest(&(&shader.path, text)),
            names,
            paths,
        }
    }
}

/// A compile time shader value definition to be inlined into the shader source.
/// Variant tuples contain the name of the definition, and the value.
#[expect(missing_docs, reason = "Enum variants are self-explanatory")]
#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq, Eq, Debug, Hash)]
pub enum ShaderDefVal {
    Bool(Cow<'static, str>, bool),
    Int(Cow<'static, str>, i32),
    UInt(Cow<'static, str>, u32),
}

impl From<&'static str> for ShaderDefVal {
    fn from(key: &'static str) -> Self {
        ShaderDefVal::Bool(key.into(), true)
    }
}

impl From<String> for ShaderDefVal {
    fn from(key: String) -> Self {
        ShaderDefVal::Bool(key.into(), true)
    }
}

impl ShaderDefVal {
    /// Returns the value of the define as a string.
    pub fn value_as_string(&self) -> String {
        match self {
            ShaderDefVal::Bool(_, def) => def.to_string(),
            ShaderDefVal::Int(_, def) => def.to_string(),
            ShaderDefVal::UInt(_, def) => def.to_string(),
        }
    }
}

/// Where a job on another thread leaves the composed source.
type Slot = Arc<Mutex<Option<Result<Composed, ShaderCacheError>>>>;

/// The source, and the shaders in it that the list of imports does not name.
type Composed = (String, Vec<AssetId<Shader>>);

static COMPOSED: OnceLock<PathBuf> = OnceLock::new();

/// Keeps composed shaders in this folder, so that the next start does not compose them again.
/// Files are named after everything that went into them.
pub fn keep_composed_in(folder: PathBuf) {
    let _ = std::fs::create_dir_all(&folder);
    let _ = COMPOSED.set(folder);
}

/// The folder given to [`keep_composed_in`].
pub fn kept_in() -> Option<&'static PathBuf> {
    COMPOSED.get()
}

/// Sources up to this many bytes, imports included, are composed at once instead of on another
/// thread. The engine waits for some of them within a frame.
const SMALL: usize = 40_000;

/// Runs a job on one of a few threads kept for composing shaders.
fn spawn(job: Box<dyn FnOnce() + Send>) {
    type Job = Box<dyn FnOnce() + Send>;
    static QUEUE: OnceLock<Mutex<mpsc::Sender<Job>>> = OnceLock::new();
    let queue = QUEUE.get_or_init(|| {
        let (send, receive) = mpsc::channel::<Job>();
        let receive = Arc::new(Mutex::new(receive));
        let cores = std::thread::available_parallelism().map_or(4, core::num::NonZero::get);
        for i in 0..(cores / 2).clamp(1, 8) {
            let receive = receive.clone();
            let _ = std::thread::Builder::new()
                .name(alloc::format!("shaders {i}"))
                .stack_size(8 << 20)
                .spawn(move || loop {
                    let job = receive.lock().map(|r| r.recv());
                    let Ok(Ok(job)) = job else { return };
                    job();
                });
        }
        Mutex::new(send)
    });
    if let Ok(queue) = queue.lock() {
        let _ = queue.send(job);
    }
}

/// Everything needed to compose one variant of a shader away from the cache.
struct Recipe {
    root: AssetId<Shader>,
    module_path: wesl::syntax::ModulePath,
    options: wesl::CompileOptions,
    constants: String,
    /// The shader and all it imports.
    closure: Vec<AssetId<Shader>>,
    module_path_to_asset_id: HashMap<wesl::syntax::ModulePath, AssetId<Shader>>,
    shaders: HashMap<AssetId<Shader>, Arc<Shader>>,
}

impl Recipe {
    /// A name for the result that changes with every input.
    fn key(&self) -> String {
        use core::hash::Hasher;
        let mut parts: Vec<(&str, &str)> = self
            .closure
            .iter()
            .filter_map(|id| self.shaders.get(id))
            .map(|s| (s.path.as_str(), s.source.as_str()))
            .collect();
        parts.sort_unstable();
        let mut flags: Vec<String> = self
            .options
            .features
            .flags
            .iter()
            .map(|(k, v)| alloc::format!("{k}={v:?}"))
            .collect();
        flags.sort_unstable();
        let half = |salt: u64| {
            #[expect(deprecated, reason = "the default hasher may change between compilers")]
            let mut h = core::hash::SipHasher::new_with_keys(salt, 0x5eed);
            (env!("CARGO_PKG_VERSION"), &parts, &flags, &self.constants).hash(&mut h);
            h.finish()
        };
        alloc::format!("{:016x}{:016x}", half(1), half(2))
    }

    fn compose(&self) -> Result<Composed, ShaderCacheError> {
        let file = COMPOSED.get().map(|f| f.join(self.key() + ".wgsl"));
        let kept = file.as_ref().filter(|f| f.exists());
        if let Some(text) = kept.and_then(|f| cost::KEPT.count(|| std::fs::read_to_string(f).ok()))
        {
            // Written to the end?
            if text.ends_with(END) {
                return Ok((text, Vec::new()));
            }
        }
        let resolver = ShaderResolver::new(
            &self.module_path_to_asset_id,
            &self.shaders,
            &self.constants,
        );
        let compiled = cost::COMPOSED
            .count(|| wesl::compile(&self.module_path, &self.options, &resolver))
            .map_err(|error| {
                // We use render_plain to avoid rendering ANSI codes
                // Workaround for: https://github.com/tokio-rs/tracing/issues/3378
                if is_module_not_found(&error) {
                    let path = self.shaders.get(&self.root).map_or("", |s| s.path.as_str());
                    debug!(
                        "Shader `{path}` has an unresolved import:\n{}",
                        error.diagnostic().render_plain()
                    );
                    ShaderCacheError::ShaderImportNotYetAvailable
                } else {
                    ShaderCacheError::ProcessShaderError(error.diagnostic().render_plain())
                }
            })?;
        let others: Vec<_> = compiled
            .modules
            .iter()
            .filter_map(|m| {
                let path = resolver.canonical(&m.path);
                self.module_path_to_asset_id.get(&path).copied()
            })
            .filter(|id| !self.closure.contains(id))
            .collect();
        let mut text = compiled.to_string();
        text.push_str(END);
        if let Some(file) = file.filter(|_| others.is_empty()) {
            let part = file.with_extension(alloc::format!("{:?}", std::thread::current().id()));
            if std::fs::write(&part, &text).is_ok() {
                let _ = std::fs::rename(&part, &file);
            }
        }
        Ok((text, others))
    }
}

const END: &str = "\n// end\n";

impl<ShaderModule, RenderDevice> ShaderCache<ShaderModule, RenderDevice> {
    /// Creates a new [`ShaderCache`] with the given shader module loading
    /// function. `load_module` is responsible for actually compiling shader
    /// source into a module usable by the render device.
    pub fn new(
        device: RenderDevice,
        load_module: fn(
            &RenderDevice,
            ShaderCacheSource,
            &ValidateShader,
        ) -> Result<ShaderModule, ShaderCacheError>,
    ) -> Self {
        Self {
            device,
            load_module,
            data: Default::default(),
            module_path_to_asset_id: Default::default(),
            shaders: Default::default(),
            jobs: Default::default(),
            import_path_shaders: Default::default(),
            waiting_on_import: Default::default(),
            finished: Default::default(),
            words: Default::default(),
        }
    }

    /// Looks for a stage that came finished with the program, see [`finished`]. Gives the
    /// module and the name of its function.
    pub fn finished(
        &mut self,
        pipeline: CachedPipelineId,
        id: AssetId<Shader>,
        shader_defs: &[ShaderDefVal],
        stage: finished::Stage,
        entry: Option<&str>,
        bindings: &[[u32; 3]],
        zero: bool,
    ) -> Option<(Arc<ShaderModule>, String)> {
        let pack = finished::pack();
        if pack.is_none() && !finished::listing() {
            return None;
        }
        let shader = self.shaders.get(&id)?.clone();
        if !matches!(shader.source, Source::Wesl(_)) {
            return None;
        }
        let (flags, constants) = self.settings(id, &shader, shader_defs);
        let wish = finished::Wish {
            shader: shader.path.clone(),
            stage,
            entry: entry.map(Into::into),
            flags: flags.into_iter().filter(|f| f.1).map(|f| f.0).collect(),
            constants,
            bindings: bindings.into(),
            zero,
        };
        let (wish, key) = self.name(id, wish);
        if finished::listing() {
            finished::list(wish.to_string());
        }
        let data = self.data.entry(id).or_default();
        if let Some(found) = self.finished.get(&key) {
            data.pipelines.insert(pipeline);
            return Some(found.clone());
        }
        let Some((entry, code)) = pack?.find(key) else {
            // The list in the repository is too old, or this device wants something else.
            tracing::info!("not finished while packing: {wish}");
            return None;
        };
        let source = ShaderCacheSource::Finished(entry, code);
        let load = || (self.load_module)(&self.device, source, &ValidateShader::Disabled);
        let module = Arc::new(cost::FINISHED.count(load).ok()?);
        data.pipelines.insert(pipeline);
        let found = (module, entry.to_string());
        self.finished.insert(key, found.clone());
        for dep in self.closure(id).into_iter().filter(|d| *d != id) {
            self.data.entry(dep).or_default().dependents.insert(id);
        }
        Some(found)
    }

    /// Takes from the wish what the sources never mention, and finds what it is known by.
    fn name(
        &self,
        id: AssetId<Shader>,
        mut wish: finished::Wish,
    ) -> (finished::Wish, finished::Key) {
        let closure = self.closure(id);
        let all: Vec<_> = closure.iter().filter_map(|id| self.words.get(id)).collect();
        let used = |name: &String| all.iter().any(|w| w.names.contains(name));
        wish.flags.retain(used);
        wish.constants.retain(|name, _| used(name));
        wish.flags.retain(|name| !wish.constants.contains_key(name));
        let key = finished::key(&wish, all.iter().map(|w| w.digest).collect());
        (wish, key)
    }

    /// Composes a wish from a list. All its shaders must be here.
    pub(crate) fn forge(
        &mut self,
        wish: &finished::Wish,
    ) -> Result<finished::Forged, ShaderCacheError> {
        let wrong = |what: &str| {
            ShaderCacheError::ProcessShaderError(alloc::format!("{what} in the wish `{wish}`"))
        };
        let found = self.shaders.iter().find(|s| s.1.path == wish.shader);
        let (id, shader) = found
            .map(|(id, s)| (*id, s.clone()))
            .ok_or_else(|| wrong("unknown shader"))?;
        let mut defs: Vec<ShaderDefVal> = wish.flags.iter().cloned().map(Into::into).collect();
        for (name, value) in &wish.constants {
            defs.push(match (value.parse(), value.parse()) {
                (Ok(v), _) => ShaderDefVal::UInt(name.clone().into(), v),
                (_, Ok(v)) => ShaderDefVal::Int(name.clone().into(), v),
                _ => return Err(wrong("odd value")),
            });
        }
        let (_, key) = self.name(id, wish.clone());
        let (source, others) = self.recipe(id, &shader, &defs)?.compose()?;
        if !others.is_empty() {
            // The key would not change with them.
            let paths = others.iter().filter_map(|id| self.shaders.get(id));
            let paths: Vec<_> = paths.map(|s| s.path.as_str()).collect();
            return Err(wrong(&alloc::format!(
                "{} used but not imported",
                paths.join(", ")
            )));
        }
        Ok(finished::Forged { key, source })
    }

    /// Attempts to retrieve or create a compiled shader module for the given
    /// shader id and shader definitions.
    ///
    /// The provided `pipeline` is tracked so it may later be reported "dirty"
    /// when a shader is removed or replaced.
    ///
    /// Note that the cache is keyed by `id` and `shader_defs`, meaning providing
    /// the same `shader_defs` in a different order, or with redundancies, will
    /// not result in cache hits, and thus require re-composing the module and
    /// calling `load_module` again.
    pub fn get(
        &mut self,
        pipeline: CachedPipelineId,
        id: AssetId<Shader>,
        shader_defs: &[ShaderDefVal],
    ) -> Result<Arc<ShaderModule>, ShaderCacheError> {
        let load = |source: ShaderCacheSource, check: &ValidateShader| {
            cost::MODULES
                .count(|| (self.load_module)(&self.device, source, check))
                .map(Arc::new)
        };
        let shader = self
            .shaders
            .get(&id)
            .ok_or(ShaderCacheError::ShaderNotLoaded(id))?;

        let data = self.data.entry(id).or_default();

        // Wesl imports are scanned as both module and item candidates.
        if !matches!(shader.source, Source::Wesl(_)) {
            let n_asset_imports = shader
                .imports
                .iter()
                .filter(|import| matches!(import, ShaderImport::AssetPath(_)))
                .count();
            let n_resolved_asset_imports = data
                .resolved_imports
                .keys()
                .filter(|import| matches!(import, ShaderImport::AssetPath(_)))
                .count();
            if n_asset_imports != n_resolved_asset_imports {
                return Err(ShaderCacheError::ShaderImportNotYetAvailable);
            }
        }

        data.pipelines.insert(pipeline);

        if let EntryRef::Occupied(entry) = data.processed_shaders.entry_ref(shader_defs) {
            return Ok(entry.get().clone());
        }

        let mut dependencies = Vec::new();
        let module = match &shader.source {
            Source::SpirV(source) => {
                let source = ShaderCacheSource::SpirV(source.as_ref());
                load(source, &shader.validate_shader)?
            }
            Source::Wgsl(source) => {
                let source = ShaderCacheSource::Wgsl(source.to_string());
                load(source, &shader.validate_shader)?
            }
            Source::Wesl(_) => {
                let job = (id, Box::<[ShaderDefVal]>::from(shader_defs));
                let (composed, others) = if let Some(slot) = self.jobs.get(&job) {
                    let done = slot.lock().ok().and_then(|mut s| s.take());
                    let Some(done) = done else {
                        // The pipeline asks again in the next frame.
                        return Err(ShaderCacheError::ShaderImportNotYetAvailable);
                    };
                    self.jobs.remove(&job);
                    done?
                } else {
                    debug!("processing shader {id}, with shader defs {shader_defs:?}");
                    let recipe = self.recipe(id, shader, shader_defs)?;
                    let size: usize = recipe
                        .closure
                        .iter()
                        .filter_map(|id| self.shaders.get(id))
                        .map(|s| s.source.as_str().len())
                        .sum();
                    if size > SMALL {
                        let slot = Slot::default();
                        self.jobs.insert(job, slot.clone());
                        spawn(Box::new(move || {
                            let done = recipe.compose();
                            if let Ok(mut s) = slot.lock() {
                                *s = Some(done);
                            }
                        }));
                        return Err(ShaderCacheError::ShaderImportNotYetAvailable);
                    }
                    recipe.compose()?
                };
                dependencies = self.closure(id);
                dependencies.extend(others);
                // Not on the other thread: the device keeps errors per scope, not per thread.
                let source = ShaderCacheSource::Wgsl(composed);
                load(source, &shader.validate_shader)?
            }
        };
        let data = self.data.entry(id).or_default();
        data.processed_shaders
            .insert(shader_defs.into(), module.clone());
        for dep_id in dependencies.into_iter().filter(|d| *d != id) {
            self.data.entry(dep_id).or_default().dependents.insert(id);
        }

        Ok(module)
    }

    /// Hands out all modules that were made from source, for the caller to drop. They hold the whole
    /// parsed shader, and pipelines that are there do not need them. Another variant is made anew.
    pub fn take_modules(&mut self) -> Vec<Arc<ShaderModule>> {
        let made = |d: &mut ShaderData<_>| core::mem::take(&mut d.processed_shaders);
        self.data.values_mut().flat_map(made).map(|m| m.1).collect()
    }

    /// The shader and everything it imports, directly or not.
    fn closure(&self, id: AssetId<Shader>) -> Vec<AssetId<Shader>> {
        let mut visited = HashSet::new();
        let mut to_visit = vec![id];
        let mut found = Vec::new();
        while let Some(id) = to_visit.pop() {
            if !visited.insert(id) {
                continue;
            }
            let Some(shader) = self.shaders.get(&id) else {
                continue;
            };
            found.push(id);
            let paths = self.words.get(&id).map_or(&[][..], |w| &w.paths);
            to_visit.extend(
                shader
                    .imports
                    .iter()
                    .chain(paths)
                    .filter_map(|i| self.import_path_shaders.get(i)),
            );
        }
        found
    }

    /// Definitions that are on or off, and those with a value.
    fn settings(
        &self,
        id: AssetId<Shader>,
        shader: &Shader,
        shader_defs: &[ShaderDefVal],
    ) -> (HashMap<String, bool>, BTreeMap<String, String>) {
        let closure = self.closure(id);
        let (mut flags, mut constants) = (HashMap::default(), BTreeMap::new());
        let inherited = closure
            .iter()
            .filter(|dep| **dep != id)
            .filter_map(|dep| self.shaders.get(dep))
            .flat_map(|dep| dep.shader_defs.iter());
        for shader_def in inherited
            .chain(shader_defs.iter())
            .chain(shader.shader_defs.iter())
        {
            let (key, on) = match shader_def {
                ShaderDefVal::Bool(key, value) => (key, *value),
                ShaderDefVal::Int(key, value) => {
                    constants.insert(key.to_string(), value.to_string());
                    (key, true)
                }
                ShaderDefVal::UInt(key, value) => {
                    constants.insert(key.to_string(), value.to_string());
                    (key, true)
                }
            };
            flags.insert(key.to_string(), on);
        }
        (flags, constants)
    }

    fn recipe(
        &self,
        id: AssetId<Shader>,
        shader: &Shader,
        shader_defs: &[ShaderDefVal],
    ) -> Result<Recipe, ShaderCacheError> {
        let Some(module_path) = wesl_module_path(&shader.import_path) else {
            return Err(ShaderCacheError::ProcessShaderError(alloc::format!(
                "Wesl shader `{}` has a malformed import path `{:?}`",
                shader.path,
                shader.import_path
            )));
        };
        let (flags, constants) = self.settings(id, shader, shader_defs);
        let mut options = wesl::CompileOptions {
            imports: true,
            condcomp: true,
            visibility: false,
            ..Default::default()
        };
        options.features.flags = flags.into_iter().map(|(k, v)| (k, v.into())).collect();
        let constants = constants
            .iter()
            .map(|(name, value)| alloc::format!("const {name} = {value};\n"))
            .collect();
        Ok(Recipe {
            root: id,
            module_path,
            options,
            constants,
            closure: self.closure(id),
            module_path_to_asset_id: self.module_path_to_asset_id.clone(),
            shaders: self.shaders.clone(),
        })
    }

    fn clear(&mut self, id: AssetId<Shader>) -> Vec<CachedPipelineId> {
        let mut shaders_to_clear = vec![id];
        let mut visited = HashSet::new();
        let mut pipelines_to_queue = Vec::new();
        while let Some(handle) = shaders_to_clear.pop() {
            if !visited.insert(handle) {
                continue;
            }
            self.jobs.retain(|(id, _), _| *id != handle);
            if let Some(data) = self.data.get_mut(&handle) {
                data.processed_shaders.clear();
                pipelines_to_queue.extend(data.pipelines.iter().copied());
                shaders_to_clear.extend(data.dependents.iter().copied());
            }
        }

        pipelines_to_queue
    }

    /// Inserts and possibly replaces a shader at the given asset id.
    ///
    /// Returns a vec of which cached pipelines depended on it
    /// (directly or indirectly via a shader import) and thus must be recompiled.
    pub fn set_shader(&mut self, id: AssetId<Shader>, shader: Shader) -> Vec<CachedPipelineId> {
        let mut pipelines_to_queue = self.clear(id);
        let path = &shader.import_path;
        self.import_path_shaders.insert(path.clone(), id);
        if let Some(waiting_shaders) = self.waiting_on_import.get_mut(path) {
            for waiting_shader in waiting_shaders.drain(..) {
                // resolve waiting shader import
                let data = self.data.entry(waiting_shader).or_default();
                data.resolved_imports.insert(path.clone(), id);
                // add waiting shader as dependent of this shader
                let data = self.data.entry(id).or_default();
                data.dependents.insert(waiting_shader);
            }
        }

        for import in shader.imports.iter() {
            if let Some(import_id) = self.import_path_shaders.get(import).copied() {
                // resolve import because it is currently available
                let data = self.data.entry(id).or_default();
                data.resolved_imports.insert(import.clone(), import_id);
                // add this shader as a dependent of the import
                let data = self.data.entry(import_id).or_default();
                data.dependents.insert(id);
            } else {
                let waiting = self.waiting_on_import.entry(import.clone()).or_default();
                waiting.push(id);
            }
        }

        if let Source::Wesl(_) = shader.source {
            match wesl_module_path(&shader.import_path) {
                Some(module_path) => {
                    if let Some(existing) = self.module_path_to_asset_id.get(&module_path).copied()
                        && existing != id
                    {
                        warn!(
                            "Shader module path `{module_path}` was registered to a different \
                            shader, replacing with `{}`",
                            shader.path
                        );
                        pipelines_to_queue.extend(self.clear(existing));
                    }
                    self.module_path_to_asset_id.insert(module_path, id);
                }
                None => warn!(
                    "Shader `{}` has a malformed import path `{:?}`",
                    shader.path, shader.import_path
                ),
            }
        }
        if finished::listing() {
            finished::list(alloc::format!("shader {}", shader.path));
        }
        self.words.insert(id, Words::new(&shader));
        self.shaders.insert(id, Arc::new(shader));
        pipelines_to_queue
    }

    /// Removes the shader with the given asset id.
    ///
    /// Returns a vec of which cached pipelines depended on it
    /// (directly or indirectly via a shader import) and thus must be recompiled.
    pub fn remove(&mut self, id: AssetId<Shader>) -> Vec<CachedPipelineId> {
        let pipelines_to_queue = self.clear(id);
        self.words.remove(&id);
        if let Some(shader) = self.shaders.remove(&id) {
            if self.import_path_shaders.get(&shader.import_path) == Some(&id) {
                self.import_path_shaders.remove(&shader.import_path);
            }
            if let Source::Wesl(_) = shader.source
                && let Some(module_path) = wesl_module_path(&shader.import_path)
                && self.module_path_to_asset_id.get(&module_path) == Some(&id)
            {
                self.module_path_to_asset_id.remove(&module_path);
            }
        }

        pipelines_to_queue
    }
}

/// A Wesl import resolver. Maps module paths to actual Wesl shader source.
pub struct ShaderResolver<'a> {
    module_path_to_asset_id: &'a HashMap<wesl::syntax::ModulePath, AssetId<Shader>>,
    shaders: &'a HashMap<AssetId<Shader>, Arc<Shader>>,
    constants_source: &'a str,
}

impl<'a> ShaderResolver<'a> {
    fn canonical(&self, path: &wesl::syntax::ModulePath) -> wesl::syntax::ModulePath {
        wesl::Resolver::canonical_path(self, path)
    }

    /// Creates a shader resolver with the given map of module paths to shader asset ids,
    /// map of shader asset ids to shader source, and the source of the virtual
    /// `constants` module. This resolver is not meant to be long living.
    pub fn new(
        module_path_to_asset_id: &'a HashMap<wesl::syntax::ModulePath, AssetId<Shader>>,
        shaders: &'a HashMap<AssetId<Shader>, Arc<Shader>>,
        constants_source: &'a str,
    ) -> Self {
        Self {
            module_path_to_asset_id,
            shaders,
            constants_source,
        }
    }
}

impl<'a> wesl::Resolver for ShaderResolver<'a> {
    fn resolve_source(
        &self,
        module_path: &wesl::syntax::ModulePath,
    ) -> Result<Cow<'_, str>, wesl::error::ResolveError> {
        let module_path = self.canonical_path(module_path);
        if module_path.origin == wesl::syntax::PathOrigin::Package("constants".to_string())
            && module_path.components.is_empty()
        {
            return Ok(Cow::Borrowed(self.constants_source));
        }
        let asset_id = self
            .module_path_to_asset_id
            .get(&module_path)
            .ok_or_else(|| {
                wesl::error::ResolveError::ModuleNotFound(
                    module_path.clone(),
                    "no shader registered for this module path".to_string(),
                )
            })?;

        let shader = self.shaders.get(asset_id).ok_or_else(|| {
            wesl::error::ResolveError::ModuleNotFound(
                module_path.clone(),
                "shader asset not loaded".to_string(),
            )
        })?;
        Ok(Cow::Borrowed(shader.source.as_str()))
    }

    fn canonical_path(&self, module_path: &wesl::syntax::ModulePath) -> wesl::syntax::ModulePath {
        match &module_path.origin {
            wesl::syntax::PathOrigin::Package(pkg) if pkg.contains('/') => {
                wesl::syntax::ModulePath {
                    origin: wesl::syntax::PathOrigin::Package(
                        pkg.rsplit('/').next().unwrap().to_string(),
                    ),
                    components: module_path.components.clone(),
                }
            }
            _ => module_path.clone(),
        }
    }

    fn display_name(&self, module_path: &wesl::syntax::ModulePath) -> Option<String> {
        let module_path = self.canonical_path(module_path);
        let asset_id = self.module_path_to_asset_id.get(&module_path)?;
        let shader = self.shaders.get(asset_id)?;
        Some(shader.path.clone())
    }
}

/// Type of error returned by a `PipelineCache` when the creation of a GPU pipeline object failed.
#[expect(missing_docs, reason = "Enum variants are self-explanatory")]
#[derive(Error, Debug)]
pub enum ShaderCacheError {
    #[error(
        "Pipeline could not be compiled because the following shader could not be loaded: {0:?}"
    )]
    ShaderNotLoaded(AssetId<Shader>),
    #[error("Failed to process shader:\n{0}")]
    ProcessShaderError(String),
    #[error("Shader import not yet available.")]
    ShaderImportNotYetAvailable,
    #[error("Could not create shader module: {0}")]
    CreateShaderModule(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_cache() -> ShaderCache<String, ()> {
        ShaderCache::new((), |_, source, _| match source {
            ShaderCacheSource::Wgsl(wgsl) => Ok(wgsl),
            _ => panic!("expected wgsl output"),
        })
    }

    #[test]
    fn import_resolution() {
        let mut cache = test_cache();

        let (maths_id, lighting_id, root_id) = set_test_shaders(&mut cache);

        let compiled = cache
            .get(0, root_id, &[ShaderDefVal::Bool("BRIGHT".into(), true)])
            .unwrap();
        assert!(compiled.contains("fn fragment"));
        assert!(compiled.contains("* 2.0"));
        assert!(compiled.contains("+ 0.1"));

        let (maths, lighting, _) = test_shaders();
        assert!(cache.set_shader(lighting_id, lighting).contains(&0));
        let _ = cache.get(0, root_id, &[ShaderDefVal::Bool("BRIGHT".into(), true)]);
        assert!(cache.set_shader(maths_id, maths).contains(&0));
    }

    #[test]
    fn constants_module() {
        let mut cache = test_cache();
        let mut shader = Shader::from_wesl(
            r#"
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> scale: f32;
var<uniform> batch: array<vec4<f32>, constants::BATCH_SIZE>;

@fragment
fn fragment() -> @location(0) vec4<f32> {
    return vec4<f32>(scale) + batch[0];
}
"#,
            "shaders/constants_user.wesl",
        );
        shader.shader_defs = vec![ShaderDefVal::UInt("BATCH_SIZE".into(), 4)];
        let id = AssetId::Uuid {
            uuid: bevy_asset::uuid::Uuid::from_u128(7),
        };
        cache.set_shader(id, shader);

        let compiled = cache
            .get(
                0,
                id,
                &[ShaderDefVal::UInt("MATERIAL_BIND_GROUP".into(), 2)],
            )
            .unwrap();
        assert!(compiled.contains("= 2;"));
        assert!(compiled.contains("= 4;"));
    }

    #[test]
    fn compile_error_display_names() {
        let mut cache = test_cache();
        let (maths, _, root) = test_shaders();
        let (maths_id, lighting_id, root_id) = test_ids();
        let broken_lighting = Shader::from_wesl(
            "fn brighten(x: f32) -> f32 { return x + ; }",
            "embedded://bevy_pbr/render/lighting.wesl",
        );
        cache.set_shader(maths_id, maths);
        cache.set_shader(lighting_id, broken_lighting);
        cache.set_shader(root_id, root);

        let error = cache
            .get(0, root_id, &[ShaderDefVal::Bool("BRIGHT".into(), true)])
            .expect_err("syntax error");
        let ShaderCacheError::ProcessShaderError(message) = error else {
            panic!("expected ProcessShaderError, got: {error:?}");
        };
        assert!(message.contains("embedded://bevy_pbr/render/lighting.wesl"));
    }

    #[test]
    fn import_retry() {
        let mut cache = test_cache();
        let (maths, lighting, root) = test_shaders();
        let (maths_id, lighting_id, root_id) = test_ids();

        cache.set_shader(root_id, root);
        assert!(matches!(
            cache.get(0, root_id, &[]),
            Err(ShaderCacheError::ShaderImportNotYetAvailable)
        ));

        cache.set_shader(lighting_id, lighting);
        cache.set_shader(maths_id, maths);
        cache.get(0, root_id, &[]).unwrap();
    }

    #[test]
    fn modules_are_made_again_after_they_were_taken() {
        let mut cache = test_cache();
        let (maths_id, lighting_id, root_id) = test_ids();
        let (maths, lighting, root) = test_shaders();
        cache.set_shader(maths_id, maths);
        cache.set_shader(lighting_id, lighting.clone());
        cache.set_shader(root_id, root);
        let first = cache.get(0, root_id, &["BRIGHT".into()]).unwrap();
        cache.get(1, root_id, &[]).unwrap();

        let taken = cache.take_modules();
        assert_eq!(taken.len(), 2);
        drop(taken);
        // Nobody else holds it, so its memory goes with the pipeline that asked for it.
        assert_eq!(Arc::strong_count(&first), 1);
        assert_eq!(cache.take_modules().len(), 0);

        // The same parts once more, in any order, and a changed file still reaches the pipelines
        // made before.
        let second = cache.get(2, root_id, &["BRIGHT".into()]).unwrap();
        let [first, second] = [&first, &second].map(|text| {
            let mut lines: Vec<_> = text.lines().collect();
            lines.sort_unstable();
            lines
        });
        assert_eq!(first, second);
        let mut again = cache.set_shader(lighting_id, lighting);
        again.sort_unstable();
        assert_eq!(again, [0, 1, 2]);
    }

    fn test_shaders() -> (Shader, Shader, Shader) {
        let maths = Shader::from_wesl(
            "fn double(x: f32) -> f32 { return x * 2.0; }",
            "embedded://bevy_render/maths.wesl",
        );
        let lighting = Shader::from_wesl(
            "fn brighten(x: f32) -> f32 { return x + 0.1; }",
            "embedded://bevy_pbr/render/lighting.wesl",
        );
        let root = Shader::from_wesl(
            r#"
import bevy_pbr::render::lighting::brighten;

@fragment
fn fragment() -> @location(0) vec4<f32> {
    var value = bevy_render::maths::double(1.0);
    @if(BRIGHT) { value = brighten(value); }
    return vec4<f32>(value);
}
"#,
            "shaders/root.wesl",
        );
        (maths, lighting, root)
    }

    fn test_ids() -> (AssetId<Shader>, AssetId<Shader>, AssetId<Shader>) {
        let id = |n| AssetId::Uuid {
            uuid: bevy_asset::uuid::Uuid::from_u128(n),
        };
        (id(1), id(2), id(3))
    }

    #[test]
    fn library_def_scoping() {
        let mut cache = test_cache();
        let id = |n| AssetId::Uuid {
            uuid: bevy_asset::uuid::Uuid::from_u128(n),
        };

        let mut lib_a = Shader::from_wesl(
            "var<uniform> batch_a: array<vec4<f32>, constants::BATCH_SIZE>;",
            "embedded://bevy_a/bindings.wesl",
        );
        lib_a.shader_defs = vec![ShaderDefVal::UInt("BATCH_SIZE".into(), 3)];
        let mut lib_b = Shader::from_wesl(
            "var<uniform> batch_b: array<vec4<f32>, constants::BATCH_SIZE>;",
            "embedded://bevy_b/bindings.wesl",
        );
        lib_b.shader_defs = vec![ShaderDefVal::UInt("BATCH_SIZE".into(), 7)];

        let root_a = Shader::from_wesl(
            r#"
import bevy_a::bindings::batch_a;
@fragment
fn fragment() -> @location(0) vec4<f32> { return batch_a[0]; }
"#,
            "shaders/root_a.wesl",
        );
        let root_b = Shader::from_wesl(
            r#"
import bevy_b::bindings::batch_b;
@fragment
fn fragment() -> @location(0) vec4<f32> { return batch_b[0]; }
"#,
            "shaders/root_b.wesl",
        );

        cache.set_shader(id(1), lib_a);
        cache.set_shader(id(2), lib_b);
        cache.set_shader(id(3), root_a);
        cache.set_shader(id(4), root_b);

        let compiled_a = cache.get(0, id(3), &[]).unwrap();
        let compiled_b = cache.get(1, id(4), &[]).unwrap();
        assert!(compiled_a.contains("= 3;") && !compiled_a.contains("= 7;"));
        assert!(compiled_b.contains("= 7;") && !compiled_b.contains("= 3;"));
    }

    #[test]
    fn cyclic_import_invalidation() {
        let mut cache = test_cache();
        let id = |n| AssetId::Uuid {
            uuid: bevy_asset::uuid::Uuid::from_u128(n),
        };
        let module_a = Shader::from_wesl(
            "import bevy_cycle::b::from_b;\nfn from_a() -> f32 { return 1.0; }",
            "embedded://bevy_cycle/a.wesl",
        );
        let module_b = Shader::from_wesl(
            "import bevy_cycle::a::from_a;\nfn from_b() -> f32 { return 2.0; }",
            "embedded://bevy_cycle/b.wesl",
        );
        cache.set_shader(id(1), module_a);
        cache.set_shader(id(2), module_b);
        let module_a = Shader::from_wesl(
            "import bevy_cycle::b::from_b;\nfn from_a() -> f32 { return 3.0; }",
            "embedded://bevy_cycle/a.wesl",
        );
        cache.set_shader(id(1), module_a);
    }

    fn set_test_shaders(
        cache: &mut ShaderCache<String, ()>,
    ) -> (AssetId<Shader>, AssetId<Shader>, AssetId<Shader>) {
        let (maths, lighting, root) = test_shaders();
        let (maths_id, lighting_id, root_id) = test_ids();
        cache.set_shader(maths_id, maths);
        cache.set_shader(lighting_id, lighting);
        cache.set_shader(root_id, root);
        (maths_id, lighting_id, root_id)
    }
}
