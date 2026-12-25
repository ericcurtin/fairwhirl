# SPDX-License-Identifier: Apache-2.0
"""Download the CC0 sources into SRC (skips what is there)."""
import json, os, sys, urllib.request, zipfile, hashlib
from concurrent.futures import ThreadPoolExecutor
from boulders_set import SET

SRC = os.environ.get("SRC", "/fw/assets-src/nature")
UA = {"User-Agent": "Mozilla/5.0 fairwhirl-assets"}
HDRI = {"kloofendal_48d_partly_cloudy_puresky": "8k", "kloppenheim_06_puresky": "8k", "rustig_koppie_puresky": "8k"}
TEX = ["marble_cliff_04", "marble_cliff_05", "rock_boulder_dry", "stadium_limestone_gravel_floor", "dirt_floor",
       "ganges_river_pebbles", "withered_grass", "pine_bark", "jolcham_oak_bark_01", "bark_willow",
       "japanese_camphor_bark", "sakura_bark", "palm_bark", "palm_tree_bark"]
MODEL = sorted({v[0] for v in SET.values()})
ACG = ["Grass005", "Grass008", "Grass004", "Ground093C", "Ground055S", "Ground061", "Ground096A"]
FONT = "https://dotcolon.net/files/fonts/aileron_0102.zip"


def get(url, path, md5=None):
    if os.path.exists(path):
        return path
    os.makedirs(os.path.dirname(path), exist_ok=True)
    for k in range(4):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=120) as r:
                d = r.read()
            if md5 and hashlib.md5(d).hexdigest() != md5:
                raise IOError("bad md5")
            open(path + ".part", "wb").write(d)
            os.rename(path + ".part", path)
            return path
        except Exception as e:
            err = e
    raise SystemExit(f"{url}: {err}")


def api(kind, i):
    p = get(f"https://api.polyhaven.com/{kind}/{i}", f"{SRC}/api/{kind}_{i}.json")
    return json.load(open(p))


def hdri(i, res):
    f = api("files", i)["hdri"][res]["hdr"]
    get(f["url"], f"{SRC}/hdri/{i}.hdr", f["md5"])


def tex(i):
    f = api("files", i)
    for k, n in (("Diffuse", "c"), ("nor_gl", "n"), ("Rough", "r"), ("AO", "ao"), ("Displacement", "h")):
        if k in f:
            e = f[k]["2k"].get("jpg") or f[k]["2k"]["png"]
            get(e["url"], f"{SRC}/tex/{i}/{n}{os.path.splitext(e['url'])[1]}", e["md5"])


def model(i):
    f = api("files", i)["gltf"]["2k"]["gltf"]
    get(f["url"], f"{SRC}/model/{i}/{i}.gltf", f["md5"])
    for p, e in f["include"].items():
        get(e["url"], f"{SRC}/model/{i}/{p}", e["md5"])


def acg(i):
    z = get(f"https://ambientcg.com/get?file={i}_2K-JPG.zip", f"{SRC}/acg/{i}.zip")
    d = f"{SRC}/acg/{i}"
    if not os.path.isdir(d):
        zipfile.ZipFile(z).extractall(d)


def main():
    jobs = [(hdri, a) for a in HDRI.items()] + [(tex, (i,)) for i in TEX] + [(model, (i,)) for i in MODEL] + [(acg, (i,)) for i in ACG]
    with ThreadPoolExecutor(6) as ex:
        for r in [ex.submit(f, *a) for f, a in jobs]:
            r.result()
    for i in list(HDRI) + TEX + MODEL:
        api("info", i)
    z = get(FONT, f"{SRC}/font/aileron.zip")
    zipfile.ZipFile(z).extractall(f"{SRC}/font")


if __name__ == "__main__":
    main()
    print("sources ready in", SRC)
