# Exhaustive vendor audit

Scope: every physical file under the remaining vendored dependency trees was opened as bytes. Text files were decoded and scanned in full. Binary files were validated by size, SHA-256, and magic/header classification. Vendored code is third-party and was left immutable.

| File | Kind | Bytes | Lines | SHA-256 | Findings |
| --- | --- | ---: | ---: | --- | --- |
| `vendor/bevy_render_macros-0.19.1/Cargo.toml` | text | 2257 | 90 | `23b0b222423911013ec177f222f8e38dd96e67054049740feefc78d463edf3b4` | third-party dependency, immutable; full scan markers: unsafe=4 |
| `vendor/bevy_render_macros-0.19.1/LICENSE-APACHE` | text | 10349 | 177 | `6d1d968fb225eca367cb7f0b8831ab012a35d92b547e945e17ef8e7b05c3e5cc` | third-party dependency, immutable |
| `vendor/bevy_render_macros-0.19.1/LICENSE-MIT` | text | 1055 | 20 | `9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211` | third-party dependency, immutable |
| `vendor/bevy_render_macros-0.19.1/PATCHES.md` | text | 753 | 15 | `cee916b070709c79b5196d019e3ecca3a53e00280e2fa85276b6775836759335` | third-party dependency, immutable |
| `vendor/bevy_render_macros-0.19.1/src/as_bind_group.rs` | text | 81465 | 1852 | `01c07cdf24ee13a39aa17ad35e4ad0a1eb88b88eb58db9623ce0de327bd24adf` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/bevy_render_macros-0.19.1/src/extract_component.rs` | text | 2392 | 77 | `ce0c2781d384812561d2fdbc901afbe17241592cd127235bd9050703f5636322` | third-party dependency, immutable |
| `vendor/bevy_render_macros-0.19.1/src/extract_resource.rs` | text | 924 | 28 | `b8a81fe1fd2891597313c68725b80adc81ba5584a59000b77c10f3c41a86af9f` | third-party dependency, immutable |
| `vendor/bevy_render_macros-0.19.1/src/lib.rs` | text | 3694 | 112 | `6e5464eb02da84a78eae1de730a7d68aab7125e5e509dbd43f35230e78835745` | third-party dependency, immutable |
| `vendor/bevy_render_macros-0.19.1/src/specializer.rs` | text | 12488 | 381 | `8eeefb0f40d82ce945c5bab5ca0b58829916ef970400a8e3ec6118eedc4198c2` | third-party dependency, immutable |
| `vendor/bevy_shader-0.19.1/Cargo.toml` | text | 3218 | 141 | `ceca934282468376ce7682e5f808f3c8bebf2548e36952227c79dc0e82ee9ea2` | third-party dependency, immutable; full scan markers: unsafe=4 |
| `vendor/bevy_shader-0.19.1/LICENSE-APACHE` | text | 10349 | 177 | `6d1d968fb225eca367cb7f0b8831ab012a35d92b547e945e17ef8e7b05c3e5cc` | third-party dependency, immutable |
| `vendor/bevy_shader-0.19.1/LICENSE-MIT` | text | 1055 | 20 | `9eb6f69d48a1dd764e8a33f14a584f460d3cec653477c136a95dd6df9c249211` | third-party dependency, immutable |
| `vendor/bevy_shader-0.19.1/PATCHES.md` | text | 531 | 9 | `0e63644eaf7f7ae07ea820d9f1f6363ce7581db0102358c40a711de186f044a9` | third-party dependency, immutable |
| `vendor/bevy_shader-0.19.1/src/lib.rs` | text | 2803 | 77 | `06f33bc361d5111b45b26ae1e85e38e7e99409895aa0c3f23d0df8f332d776ae` | third-party dependency, immutable |
| `vendor/bevy_shader-0.19.1/src/shader_cache.rs` | text | 19209 | 469 | `b08129c5558170f51cd8cf8aa0c249c2ed398eef9f42dc6eb2bd04cd67dad83f` | third-party dependency, immutable |
| `vendor/bevy_shader-0.19.1/src/shader.rs` | text | 16530 | 433 | `fb8df64e845591e9e93102b007cfa596499fdcb03968a8a990f0590af441f0aa` | third-party dependency, immutable; full scan markers: TODO=2 |
| `vendor/hbao/LICENSE.txt` | text | 3670 | 70 | `3a01c14fe61dd97bfccb6b38d3f35aeca219c66ee593e2ce72f626d4434c50cf` | third-party dependency, immutable |
| `vendor/hbao/README.md` | text | 413 | 10 | `166606ce19c51635f762ee7fc93980e04735d91be41f589cff0bce7110d4dcbb` | third-party dependency, immutable |
| `vendor/lewton-0.10.2/.cargo_vcs_info.json` | text | 79 | 6 | `c409185503dd60b04e34c73a804e29d2d459283310f28f2101e102fe69c1c597` | third-party dependency, immutable |
| `vendor/lewton-0.10.2/.cargo-ok` | text | 7 | 1 | `afbf9d0f3560b0fd7795e81c42a0a79ee6b6fc67e064f77826aee642cad28d91` | third-party dependency, immutable |
| `vendor/lewton-0.10.2/.editorconfig` | text | 174 | 11 | `74a2ff4e43ff717c431af7c15cc6d10c92f166693859a3ec5352aecb2f1b1d61` | third-party dependency, immutable |
| `vendor/lewton-0.10.2/.github/workflows/lewton.yml` | text | 1080 | 38 | `5f323aa629336607274ea0c7d2dac50c7aa930837c3c07c9591294be4427b0ed` | third-party dependency, immutable |
| `vendor/lewton-0.10.2/.gitignore` | text | 44 | 5 | `c6e2599101bdcf4cdb7db71ba56cf66f589cb8e4a20d39e7fe6f76cef720f852` | third-party dependency, immutable |
| `vendor/lewton-0.10.2/.rustfmt.toml` | text | 879 | 30 | `9640c8107a6f35397331a7a232ca413d356231634b398af4cd9e26fb5706ff6e` | third-party dependency, immutable |
| `vendor/lewton-0.10.2/Cargo.lock` | text | 14936 | 332 | `c934f7526172854234db921c8842a5906cd61b9807d465bbd535fb9bf7caa24e` | third-party dependency, immutable |
| `vendor/lewton-0.10.2/Cargo.toml` | text | 1618 | 65 | `61cf4173993aa38f7bdfdf5722e44dd019b79cd205d5725146313464eea33c75` | third-party dependency, immutable |
| `vendor/lewton-0.10.2/Cargo.toml.orig` | text | 1031 | 45 | `fa82bac201d5af81ad36af476115f31b4ba2328e2f4eb1d5c1740b7f4845142a` | third-party dependency, immutable |
| `vendor/lewton-0.10.2/cbindgen.toml` | text | 213 | 8 | `24f9756b57f507c0fe03daec897fa9cea05d27d6554985aa33abedeb91411260` | third-party dependency, immutable |
| `vendor/lewton-0.10.2/CHANGELOG.md` | text | 5197 | 140 | `683d8c8f1a55c2130fc254480a435984f0b12d12faef2f95e63e1d68b89b5979` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/lewton-0.10.2/examples/perf.rs` | text | 1412 | 48 | `8780ba4b945f4af86f828e4dfac783397cbd60032c72a331b95561ba893b1524` | third-party dependency, immutable |
| `vendor/lewton-0.10.2/examples/player.rs` | text | 2864 | 90 | `9e0ae9c59008accc0e96d9dcdab48411e29588b619facd4457832dc2f546bc3a` | third-party dependency, immutable |
| `vendor/lewton-0.10.2/LICENSE` | text | 11874 | 215 | `aaa56a47c957b5c3ca1f8fb9655416019269b4dff241c93d7c278cf179a96f07` | third-party dependency, immutable |
| `vendor/lewton-0.10.2/README.md` | text | 3181 | 84 | `1774e837ba7653f30bf208a075995678731da36dd0e3ab00f7702740da1b58e0` | third-party dependency, immutable; full scan markers: unsafe=3 |
| `vendor/lewton-0.10.2/src/audio.rs` | text | 42843 | 1239 | `fb77381443dedc5d17b69a307c17b13083eadd5562c303975d57b0e5ecf88f69` | third-party dependency, immutable; full scan markers: unsafe=1, TODO=9 |
| `vendor/lewton-0.10.2/src/bitpacking.rs` | text | 21219 | 590 | `fafdbf862fe4d167dfadfb8502f296aee124af81ae93009cacb11bb244eaa811` | third-party dependency, immutable; full scan markers: TODO=9 |
| `vendor/lewton-0.10.2/src/capi.rs` | text | 4209 | 148 | `6d1a8609f834a8b5067489552df4603b32daa1084d36f6186092ad33dbb333b8` | third-party dependency, immutable; full scan markers: unsafe=7 |
| `vendor/lewton-0.10.2/src/header_cached.rs` | text | 4553 | 157 | `5c64ff73b15049e575b1bcd0116e56824c2d476cfa5426d3f3257025399f35f0` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/lewton-0.10.2/src/header.rs` | text | 39251 | 1153 | `b6d8da0db66e8b2f5081c556382cbcf21132b12fb87f4ea7b3cb23264b7d1603` | third-party dependency, immutable; full scan markers: unsafe=2, TODO=5 |
| `vendor/lewton-0.10.2/src/huffman_tree.rs` | text | 16266 | 486 | `2abf431c668fc2536e1dfd3b6e6eb9b6b89fd1a3d7276ab8cf8e6b13ce850dd4` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/lewton-0.10.2/src/imdct_test.rs` | text | 41592 | 1006 | `aed12e82d649959b773813a91d73f2d6e931083e71123c397b70a680b24ee93c` | third-party dependency, immutable |
| `vendor/lewton-0.10.2/src/imdct.rs` | text | 22280 | 848 | `87cd56171ce0cbc9e15cf5cfcc7d23b7b9203002995998c4b9644cb7a2792bc1` | third-party dependency, immutable; full scan markers: TODO=2 |
| `vendor/lewton-0.10.2/src/inside_ogg.rs` | text | 13116 | 391 | `cabd995681b0a7f859cd2720fed192e16fd6fc68a106ec102677458b4e734cce` | third-party dependency, immutable |
| `vendor/lewton-0.10.2/src/lib.rs` | text | 6678 | 265 | `502376d09c170d327ef13254e266d35dbc9e9f63d14f80e605db757a9d3c5684` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/lewton-0.10.2/src/samples.rs` | text | 2437 | 104 | `af341e18511962c1fb15a8842c6ba75540187cf2250a92060a36e8da43c8ffb4` | third-party dependency, immutable |
| `vendor/naga-29.0.4/.cargo_vcs_info.json` | text | 103 | 6 | `db1c250a45393de780078fd5c08f2d5ea6b1fff9145604d73bacdf782adb50cd` | third-party dependency, immutable |
| `vendor/naga-29.0.4/.cargo-ok` | text | 7 | 1 | `afbf9d0f3560b0fd7795e81c42a0a79ee6b6fc67e064f77826aee642cad28d91` | third-party dependency, immutable |
| `vendor/naga-29.0.4/.cargo/config.toml` | text | 41 | 3 | `d5d18b58fb86ab9e06cac7ea0e2190c5e2a3934f0853edec0d5a27055e705d36` | third-party dependency, immutable |
| `vendor/naga-29.0.4/.gitattributes` | text | 33 | 2 | `ae056c046266cc9d94078ac39fe9d9c72c79aaa800ca4b51c87b9e53fb135dfe` | third-party dependency, immutable |
| `vendor/naga-29.0.4/.gitignore` | text | 182 | 20 | `ce69b4c83cbe7fcf6349b412de4e966871ceef919feac9f74991a37ef57bd310` | third-party dependency, immutable |
| `vendor/naga-29.0.4/build.rs` | text | 582 | 13 | `1819c8dd39d0265e1d5fd0ebb62b6672aba03c11658f7cf21394ae54df84b0d0` | third-party dependency, immutable |
| `vendor/naga-29.0.4/Cargo.toml` | text | 4484 | 241 | `35e5a3adfb0ecdfbc8682697174e3cb03b25100c46ef33e129c1b0d5f7c80da7` | third-party dependency, immutable |
| `vendor/naga-29.0.4/Cargo.toml.orig` | text | 4427 | 133 | `52cb12cbd66110a372c9023a7a428356900c9a0b6f6a52f9c4904a45b8384115` | third-party dependency, immutable |
| `vendor/naga-29.0.4/CHANGELOG.md` | text | 55820 | 956 | `a3a9f0d381e59daaf59cff0f465aacfa3ebeacdbf3960d1533e231b0747106a3` | third-party dependency, immutable |
| `vendor/naga-29.0.4/LICENSE.APACHE` | text | 10349 | 177 | `6d1d968fb225eca367cb7f0b8831ab012a35d92b547e945e17ef8e7b05c3e5cc` | third-party dependency, immutable |
| `vendor/naga-29.0.4/LICENSE.MIT` | text | 1099 | 22 | `2f388b63a5061c4e62e1bf8a1873fd6179cf9220183688a4f928e017fffb0f2a` | third-party dependency, immutable |
| `vendor/naga-29.0.4/PATCHES.md` | text | 1075 | 18 | `a8bddf41ef3b69104a401b962c363d47ef6b3b7e3e837d234b6518cc960ab9b3` | third-party dependency, immutable |
| `vendor/naga-29.0.4/README.md` | text | 4189 | 87 | `da8ce3797242eb7296540394aa8e3dee47680c413479bbfd5e437cc70eaa0015` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/arena/handle_set.rs` | text | 3821 | 133 | `d89ad94ee989aac540faebe2f2b0c0754c70e987a572f39bd84a11ae7dc144ce` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/arena/handle.rs` | text | 3362 | 122 | `5c9c8574759472ee141350d7520269216d72b6ddb73b3cd279ce551fafac90fa` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/arena/handlevec.rs` | text | 2943 | 107 | `984d57eaabe61f034cc6a176a40a2069721cbc52a4070a91ea5266717eba2e75` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/arena/mod.rs` | text | 10858 | 338 | `228d62a2d7260e6e4103ec5b3ba9ba65588cdb838b52acd8e338d48c491afa3e` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/arena/range.rs` | text | 4347 | 140 | `480d3305ae6f3fc77d5dbeb7a88c6a24699f8ef67028ac8fee1edc9b33dce4a4` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/arena/unique_arena.rs` | text | 8414 | 261 | `ffe092d04654594661a808587c853c0257fc6ecd4d04687ad70403de5716256e` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/continue_forward.rs` | text | 13114 | 314 | `a643b8739a5a7bb46e33741e83ae06ac14f556d9c5fafea7be5efd337f314c0c` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/dot/mod.rs` | text | 35407 | 898 | `39ea67ef1409cffbed3767116ed14ffab693dde6acf1998e1e4424c81a820b79` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/naga-29.0.4/src/back/glsl/conv.rs` | text | 8607 | 261 | `72effbbb40a3f74a7222392eb1c768e185636fa9aa1243d215a51b84b0e9b35c` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/naga-29.0.4/src/back/glsl/features.rs` | text | 30489 | 659 | `4103e55493bd84d0693a71db8653afbf3e0ee7a39db68440228e49686b1a65ad` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/glsl/keywords.rs` | text | 14247 | 503 | `028d2d25b15667546406d7bbafd74c1fb575c0ad1837181fdac37ebe28e987e9` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/glsl/mod.rs` | text | 24235 | 648 | `0827927f7c52d33a9b33b06ee7a7d20a9997a3fda90ebf9b96de7feae928007d` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/naga-29.0.4/src/back/glsl/writer.rs` | text | 205699 | 4596 | `2159633b58a4bbbe948ed6e77e4fa4787113f30d6506b424cd1d8c5d25832f4c` | third-party dependency, immutable; full scan markers: TODO=6 |
| `vendor/naga-29.0.4/src/back/hlsl/conv.rs` | text | 9883 | 252 | `6c6bca52e49e803648dea3eb5b5f10fea0317e384377b64d68d5e6c2ab854806` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/hlsl/help.rs` | text | 99912 | 2335 | `863fa202ef8258498a36c7dc4de2b6650769372172359995814d008b1c9529b7` | third-party dependency, immutable; full scan markers: TODO=3 |
| `vendor/naga-29.0.4/src/back/hlsl/keywords.rs` | text | 21881 | 941 | `075d6fc3f9fae4739d8e551373820631e2c63f46dc1bb0458d688357a2894d81` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/hlsl/mod.rs` | text | 31014 | 810 | `14fe4991b4deaebd8b107e0ca51d70e3e0b05645843b515a04645151c13e315f` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/naga-29.0.4/src/back/hlsl/ray.rs` | text | 23395 | 565 | `22f8a1336ee006efc13dbff778bd2e40e241bdd1ab820b16d3483a1f4990788b` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/hlsl/storage.rs` | text | 28551 | 648 | `ca5e73ebae07d997803cf9d4a482424ca4b86df725183e54c3989562e63f2aca` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/hlsl/writer.rs` | text | 212499 | 4847 | `2f86c6b4460e95525da3e01ef80cba1d73340fdd550f670b7eb571501804a7ba` | third-party dependency, immutable; full scan markers: TODO=6 |
| `vendor/naga-29.0.4/src/back/mod.rs` | text | 14581 | 403 | `e16a476318d48fcfbc679e9cd329b112ee888d6188af1b4daaac78b28f722440` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/naga-29.0.4/src/back/msl/keywords.rs` | text | 8869 | 396 | `c12c144f59f044112684cbb1451e2038bf85b883292b6130735d57fea0737469` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/msl/mod.rs` | text | 36672 | 885 | `b16f76c261b44b0ecb3e5b9e198f81a85ae8d77f2104c8232afd034ded9a0f2e` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/naga-29.0.4/src/back/msl/sampler.rs` | text | 4136 | 151 | `6b45fe97c8547e40089db8f4f78a695052e162fa2e0394989914b58a4333a673` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/msl/writer.rs` | text | 361240 | 8178 | `7279acb9ce1bae4d82bc349009bf39720142bc87c071adb28f26b484846f8f37` | third-party dependency, immutable; full scan markers: TODO=8 |
| `vendor/naga-29.0.4/src/back/pipeline_constants.rs` | text | 42513 | 1192 | `225abd8896dde631026c8f639f1df6377650d5f872b748f092d6eff286d1382a` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/spv/block.rs` | text | 192208 | 4232 | `9c34e2291c2f5fc18ff5420040bebfbca5c3aa34ddc2850d1288c865308123a2` | third-party dependency, immutable; full scan markers: TODO=4 |
| `vendor/naga-29.0.4/src/back/spv/f16_polyfill.rs` | text | 3285 | 105 | `a9e27fe88ffb7cdac50ea2f8eb3454d388e35c538fceaf6403daec098f60562a` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/spv/helpers.rs` | text | 7242 | 208 | `d1bfd139fff81126a30821b21f8b07cbe597219ca41cad7a38fbf24f57727de2` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/spv/image.rs` | text | 53369 | 1388 | `3e5f29188a8c025f3163bd228160bd0d3fffdcba6e6ea27de8ff43d602437a96` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/spv/index.rs` | text | 25701 | 601 | `2582fff15112b83f5d2009bc9ccba2707b4b5617c0a3328ee53a3b6fcf5dc627` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/spv/instructions.rs` | text | 42842 | 1378 | `6566bd178d2f0204a2b16ec0b45c20fa92a28d24e26a9669f889da87396cc409` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/naga-29.0.4/src/back/spv/layout.rs` | text | 7498 | 226 | `7b14790e95d85da0bb3cfde0341d83503121b21d97b881700125c7b0694a0d45` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/spv/mesh_shader.rs` | text | 42474 | 1026 | `6e9d56c67266b4fc7a68e3463ded1772f8184d070d752cb0fc0f7fab66d4ce4d` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/spv/mod.rs` | text | 44250 | 1197 | `a9b9bb290b0a3928054125d33c7387c4293ec0cd4a7644bf391580b612dd7c19` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/naga-29.0.4/src/back/spv/ray/mod.rs` | text | 168 | 7 | `2f71924c9a14f8fe2879fa299a644d6904241483adf8af65bb5b35643013b1ad` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/spv/ray/query.rs` | text | 72138 | 2004 | `97d958da62fc49cd1339e1f0e6a5ce7fa33d62a37a05e8af204acce57b6c4a9c` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/naga-29.0.4/src/back/spv/reclaimable.rs` | text | 2488 | 77 | `df6c28b9570bbd7eeb2cb38fe7935783444fc3e2c125d2fb11b07d026fd84181` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/spv/selection.rs` | text | 10232 | 261 | `8deb111f625a1635103ad81cebd9bf053f6f152f31f3e4fb57cef94cebd9bd23` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/spv/subgroup.rs` | text | 9434 | 224 | `7a9615322df660a6bfdcce8ad6f1cc23cee85704dc1ed0ea45f98465abdf194e` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/spv/writer.rs` | text | 167301 | 3849 | `8cc83f6e494e8b83e2507b3f4137695a45a7e7146e2c7160d431ee60e4d46dc9` | third-party dependency, immutable; full scan markers: unsafe=1, TODO=2 |
| `vendor/naga-29.0.4/src/back/wgsl/mod.rs` | text | 2661 | 97 | `4f1fe6a95c8d78a0490144200199ac15628de4fba356a7ad4407cfe5caed5789` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/naga-29.0.4/src/back/wgsl/polyfill/inverse/inverse_2x2_f16.wgsl` | text | 283 | 10 | `b232b6f37e84576f3bec6fa67ccaf0a3fea924ea2e13eadfa68b649dc1d3907c` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/wgsl/polyfill/inverse/inverse_2x2_f32.wgsl` | text | 283 | 10 | `50c6bedb78f8db1c54c3d262eb3bb9d0cbda01b256540ea89254c671cafc42d4` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/wgsl/polyfill/inverse/inverse_3x3_f16.wgsl` | text | 853 | 19 | `2e4b60b5b5e25f938441fade81afe6b92eb9a33ab0dc9d2ade78b849977e299b` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/wgsl/polyfill/inverse/inverse_3x3_f32.wgsl` | text | 853 | 19 | `0ede2351cec2558899e971985e550594749a848891a843bde28b2112b30b8968` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/wgsl/polyfill/inverse/inverse_4x4_f16.wgsl` | text | 3000 | 43 | `373a15f75a2f87ebfb089764f422ecfc830fc1b7fd3eb045d5e3fa396d12185a` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/wgsl/polyfill/inverse/inverse_4x4_f32.wgsl` | text | 3000 | 43 | `43261c8c697b96a17394fda30307e919f942d26baf2904270bb7a2abb9a79a23` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/wgsl/polyfill/mod.rs` | text | 2386 | 67 | `19e94c32db5f111e1f0e5ab74ac5739f836b57878b4521a551ed3c7ea514acab` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/back/wgsl/writer.rs` | text | 87055 | 2159 | `4728acfb586670d6cb18a271a4a3f15b6f38da3b396aafe0dc698bf10ff2efe8` | third-party dependency, immutable; full scan markers: TODO=5 |
| `vendor/naga-29.0.4/src/common/diagnostic_debug.rs` | text | 4111 | 127 | `420babb276a179808025c113c8695f6a88d055ad54df935aeecac0d4e617d891` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/common/diagnostic_display.rs` | text | 4277 | 121 | `705e995ee20b34192778e908930b304f010f8baa61c0f488cf3a4c3167c7f9d1` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/common/mod.rs` | text | 369 | 13 | `cf96ceca4a80355fc94694b60f45faf157b620315eaea9ebea867256ba54e32d` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/common/predeclared.rs` | text | 1035 | 34 | `e62364bafcd72f8edbab3b7bffcd142bd527139fe0aeb1ea1f214bd4be327940` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/common/wgsl/diagnostics.rs` | text | 2361 | 70 | `1588d2c86f4df989d5f2c40b0d8139d1c619fe10fd567ee71d152dd9d5a98475` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/common/wgsl/mod.rs` | text | 245 | 10 | `e993999d17429c2863573fe088f89903a04c5d1f1c7c325981063239ac9bc210` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/common/wgsl/to_wgsl.rs` | text | 14899 | 397 | `815c16cc9b31d8237c2bae988078937600cdf645ffc3cac08fb93270f5eb44f9` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/common/wgsl/types.rs` | text | 18092 | 491 | `3cc5c3b76c5ac7bf27bcb7d9d11901937218495ca622e1d79fd72e0d77ae74f1` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/compact/expressions.rs` | text | 17759 | 482 | `7c170c777c69444ce1b8ce69cdb5279423448c384821f3300aa48d503a30c125` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/compact/functions.rs` | text | 4363 | 122 | `613589bfa07f5e519fa136dfc6f2683ca27dd2ea684640068df05f08371b5ac7` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/compact/handle_set_map.rs` | text | 5049 | 133 | `c79c7b2d26788613329f77edc05f2af674601ca729c850af56f4db20113221a9` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/compact/mod.rs` | text | 47947 | 1301 | `c69317ec95c6a0a4019a8e83ce63c5a0601d126ce71918c72eab997febbc3e94` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/compact/statements.rs` | text | 18751 | 462 | `4dd636b42fdea287bde783a9d16dfddf3bf281dc58651702d18dd19729421570` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/compact/types.rs` | text | 3685 | 111 | `cc14e00452859267803ac3f0039e6f0bec4a60acea14ce7addf1d267b3c640ce` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/diagnostic_filter.rs` | text | 9791 | 275 | `e6dad304ea1f00dae387a5da38f1aeb5c562d31dd7889533b6e01bd6e038b754` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/error.rs` | text | 6676 | 197 | `dc8e0141b2107f57ad4b5203745b15ad4dc51e14c89e172c61071855c91b94ed` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/atomic_upgrade.rs` | text | 10047 | 274 | `e34aa98fa5bb3e07deaf64407ee58f3cc929bcfc1858bd81d3462404e9ac711d` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/glsl/ast.rs` | text | 12503 | 395 | `ea9c1ad0ef2e184d52a2c8df2f99f40e467a1ee96f894ef7989aa691fe0c6138` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/naga-29.0.4/src/front/glsl/builtins.rs` | text | 92689 | 2376 | `d5edc664a83185c9740fb403d8e5721219ddc0666c3a84aecf87d77fecc5b599` | third-party dependency, immutable; full scan markers: TODO=3 |
| `vendor/naga-29.0.4/src/front/glsl/context.rs` | text | 62615 | 1550 | `e23373fd7cfbdd6985dc8755de8de804609b0a1afdac998a6c2a3e2ff25108c3` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/glsl/error.rs` | text | 9387 | 249 | `749c19925941ba62a5ccc7126182ab18fad8e7a9a401be061e597ded5af747c7` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/glsl/functions.rs` | text | 63112 | 1624 | `8471256c1b0f1b52951eb201ab2ecefb95fc0600f9d26d3587e8e004a106836e` | third-party dependency, immutable; full scan markers: TODO=2 |
| `vendor/naga-29.0.4/src/front/glsl/lex.rs` | text | 11966 | 307 | `bcfb189d424f880f35afaf8f81ad43d6336552dbf444f707998e2cfa4d7bd013` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/naga-29.0.4/src/front/glsl/mod.rs` | text | 7264 | 235 | `5cd401e808af228c977b61b47b60b76921ab4b1019198b009808ec295dfb6dff` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/glsl/offset.rs` | text | 7194 | 191 | `5410e07eeb4ce75db01ed9831880176868e1f566441f2a1b3f938f93c217f3bc` | third-party dependency, immutable; full scan markers: TODO=2 |
| `vendor/naga-29.0.4/src/front/glsl/parser_tests.rs` | text | 19418 | 863 | `9e77908af904cf9a7e3179d9e2f27e568aab8b0962d9dee33df71e83138025df` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/glsl/parser.rs` | text | 16668 | 447 | `24afa5c21b7c3e5dfbf5d200601a5cd4d4ebbdee9381c689dca29a9678d06c38` | third-party dependency, immutable; full scan markers: TODO=2 |
| `vendor/naga-29.0.4/src/front/glsl/parser/declarations.rs` | text | 27167 | 685 | `72b618afec1837541c6aab9c4de4582f38af2acdf8d929c11aab87bb4534c328` | third-party dependency, immutable; full scan markers: TODO=3 |
| `vendor/naga-29.0.4/src/front/glsl/parser/expressions.rs` | text | 21595 | 569 | `a9336df98169b2f378fabeb0d36f6b467f9abeb60e5046254ec445fec714a9b3` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/glsl/parser/functions.rs` | text | 26371 | 662 | `6fd9b26ba47722fa88a150d067ef5019032b504c0fe33b0c69b0c414a8eca5a4` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/naga-29.0.4/src/front/glsl/parser/types.rs` | text | 17435 | 455 | `a023f5e78f0f3eb185cb4cffe426738770af0b89005177977e3e5b182f06d6fb` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/naga-29.0.4/src/front/glsl/token.rs` | text | 2518 | 140 | `98066ad157ba7ccdfea5b7c353f7f28e4205f04aa9b5b26634decbd5df6007f9` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/glsl/types.rs` | text | 13217 | 373 | `64d834df86dcdc5dc82d74698b2ff41f14e2845e2263cc43bc6abbe8e7708e3e` | third-party dependency, immutable; full scan markers: TODO=2 |
| `vendor/naga-29.0.4/src/front/glsl/variables.rs` | text | 27784 | 711 | `1883af5a1cc6525d91559342fad1fa89f6ee26e40bb364877a5d90daa8bb4e1e` | third-party dependency, immutable; full scan markers: TODO=2 |
| `vendor/naga-29.0.4/src/front/interpolator.rs` | text | 2871 | 64 | `ab2a9832f92ba9e1d189cc86d731176ffa5db7f6ed117ebfbe859ebcf20c6d0c` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/mod.rs` | text | 14121 | 380 | `ac8d2319daea8553a27b8fdda93132afa2dc82a8578757748c9e14906d695474` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/spv/convert.rs` | text | 9941 | 190 | `bc3ab34b081195cf6ef8317f8456ec93ffbaf468d93042fc445c4f5bf729778d` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/spv/error.rs` | text | 7694 | 199 | `89774a48d4825094ecb05008bd4cc03d4daf885476739b545b4ba23844e84622` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/spv/function.rs` | text | 31247 | 725 | `54b0ab5adcd418d99994366a51251a4dd126681a621ce1fe4987ab280c9d1341` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/spv/image.rs` | text | 36295 | 933 | `8657215bd72aabf8896337601b3f9a9074b6beee8cc2e56ed26e9d9d20850628` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/naga-29.0.4/src/front/spv/mod.rs` | text | 122386 | 3275 | `2cf4fb550ad2ec7c619d0e6e20b8165ae98a641169765f158a1c3800908ee90e` | third-party dependency, immutable; full scan markers: TODO=2 |
| `vendor/naga-29.0.4/src/front/spv/next_block.rs` | text | 146607 | 3129 | `c44d6fb5f95f6312b47314e49e1c2a803f0a98013c27baadac157af8d976464c` | third-party dependency, immutable; full scan markers: TODO=6 |
| `vendor/naga-29.0.4/src/front/spv/null.rs` | text | 1373 | 34 | `a04b859234d020ed4fd4ddca2be35ea50e1a77a60211d80bf1538227fb6cdb87` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/type_gen.rs` | text | 24651 | 621 | `7d4501c90fa660da6720a42c98f7b4692166c06d58c0ba07cebd4b66de37489f` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/wgsl/error.rs` | text | 65694 | 1506 | `431aad504be56426e6db3c7a4c2093dc4ba216c3f48d006bdac06f06d6da1198` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/wgsl/index.rs` | text | 8356 | 206 | `684c4652f1fdc1e0731ae3d368f89b9da34da3968d82a8566bab259f547c60a8` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/wgsl/lower/construction.rs` | text | 25131 | 615 | `0c5a8e7da31fda2018abd39b4ef15e7009e23a100e611c93fffaf7365adf680c` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/wgsl/lower/conversion.rs` | text | 19500 | 482 | `55c233656d53b471f2339f3fbeb8891d96544e8bd010ae2559f7fc3197b96341` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/wgsl/lower/mod.rs` | text | 206225 | 4865 | `87671adb0cda5dc8cac4bdf5a91c7cd481103e5553d50bf7b321b15197112a30` | third-party dependency, immutable; full scan markers: TODO=2 |
| `vendor/naga-29.0.4/src/front/wgsl/lower/template_list.rs` | text | 7005 | 201 | `f2da7530a988d7618ec1b01296f15b313e5adf505763e4b7cc363b7a8a19098f` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/wgsl/mod.rs` | text | 3199 | 106 | `161504839a6ad56994420277d86df8dbc5fad426eff1762877757adda7064c56` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/wgsl/parse/ast.rs` | text | 14137 | 447 | `6543b97bb3bf46ba8ac1dcb2390e1bdd8bf164ebd8c9736f4168346d95238bb3` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/wgsl/parse/conv.rs` | text | 26152 | 598 | `bf026bf68c4692920a74215c61cba2188b51482957f1bce66f2fd2ac71801e52` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/wgsl/parse/directive.rs` | text | 3694 | 118 | `cf4dee156804b939ffffef7827a3584416290c1b08ad7843d9ba4749814de0d1` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/wgsl/parse/directive/enable_extension.rs` | text | 12232 | 289 | `23164812fc72963ceff986d7fbe80d8cba00ae33a7305bd94a16709414223dd3` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/wgsl/parse/directive/language_extension.rs` | text | 4462 | 114 | `c5ed42752b5674061087c0b862fd832f0821fac6934f40418c805b35823b1b05` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/wgsl/parse/lexer.rs` | text | 44298 | 1266 | `a7dc897ff5382f3d58a30a2a52f503808c5bbe028b1d67f6a50e6c92a2d9ef7f` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/wgsl/parse/mod.rs` | text | 97291 | 2404 | `5fc9ea52d7b3a9b02c45263fc22eca6ff6bb812350b56871db4ebce601319be9` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/front/wgsl/parse/number.rs` | text | 16639 | 463 | `2ae8e182afed357f51e74f060ca05d6d10cc917da5b9cfdc705670d615772625` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/naga-29.0.4/src/front/wgsl/tests.rs` | text | 25308 | 1116 | `114cb2b99a87c0fa7af8582c4df6afcd5b107c3e8f8202f4c0992caf93a8cb46` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/ir/block.rs` | text | 3639 | 130 | `c24376d8abe1274a6959744605923da81cb9972b0c4a377d7f66280d32b635f1` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/ir/mod.rs` | text | 112427 | 2889 | `e6377a29d235248ae4d657b2ab374190cd98afc37fd48ffa4170c0f8c6e6aaa8` | third-party dependency, immutable; full scan markers: TODO=3 |
| `vendor/naga-29.0.4/src/keywords/mod.rs` | text | 183 | 7 | `43530de120c7b377e5a93b1c02193a6ee154941152e57a04126f81b37c312209` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/keywords/wgsl.rs` | text | 8955 | 456 | `77fc5e0b5b95b5260ceedc6eb93488e1ac8ffa0340ca5c23b554516f630eca5c` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/naga-29.0.4/src/lib.rs` | text | 4714 | 161 | `c6e33de10793ba94b0c412a831fc6d2c76f74ab160a4ee932fdc604648fa191a` | third-party dependency, immutable; full scan markers: unsafe=1, TODO=1 |
| `vendor/naga-29.0.4/src/non_max_u32.rs` | text | 5043 | 127 | `729e3bc5f6b01601759d5617ceb09cd2392dd1e59427afb4fac48e92e47e3716` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/proc/constant_evaluator.rs` | text | 189402 | 4730 | `30a60b2a698abeb3bb3122a233aced4ddcfacfab21645cf8991a440f5bdbb375` | third-party dependency, immutable; full scan markers: TODO=3 |
| `vendor/naga-29.0.4/src/proc/emitter.rs` | text | 1073 | 37 | `a4a8dccffe616c1d02ab0a264a1e4d6f232881f4928823be86f454a6ccc02126` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/proc/index.rs` | text | 27199 | 640 | `bf397e6433723c0046e0cabb9c835fdbd546ad1169515dcc0ffe36c12ca93171` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/proc/keyword_set.rs` | text | 5556 | 179 | `5b3f9cd89962055b604c39c5efb9fc1e4ab9c171d336406c5a62a8bfde99122c` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/proc/layouter.rs` | text | 10336 | 285 | `6657e7120e477471df6d5cbe54ee936e4fcdd4773e266c769eeb856b0ada8375` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/proc/mod.rs` | text | 37667 | 968 | `9e3b56a4d50008ea843b1a04fb047b2bbb71ee9973393a88828e26cfb30faeb7` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/proc/namer.rs` | text | 17192 | 416 | `af2e232767c725586345ec4912c3e07299104450cc508ce41e566480d9562596` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/proc/overloads/any_overload_set.rs` | text | 3781 | 121 | `fcabc7736f9b92a77e4a1f707af7290968746a9e0d9ab431ee6cf8b00584b489` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/proc/overloads/constructor_set.rs` | text | 5605 | 175 | `3f1251ac51250eab24aaa05860630b1cd1aae7a7e485a73fc8c618ae4cb8bd9f` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/proc/overloads/list.rs` | text | 6501 | 187 | `aec33d3f356007cb1393d71bf4aa6eb86d1c0b45cd3a99fd7ea9dd7d5268e1c6` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/proc/overloads/mathfunction.rs` | text | 8808 | 228 | `aaa39695097777a4261bf9e7d114b3f90e1fb91edf2c6decdf881e09a4c87566` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/proc/overloads/mod.rs` | text | 10833 | 238 | `7176d91f27e7c29eb02f9e1aa06d3ac86b7f61b8d4ab89216a8be11d25d53a41` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/proc/overloads/one_bits_iter.rs` | text | 2610 | 90 | `b4f6f8a861141f64d61e2b8e56ea9ec4b244780c05da64f8dd11334ec29d4413` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/proc/overloads/regular.rs` | text | 18888 | 544 | `00fb359c2ec36d232f993e8d7186345d66149e643e9f12c14bdce800527ac6d2` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/proc/overloads/rule.rs` | text | 4641 | 147 | `43c3e0547c09337458619b13deec6c7cbc43ce7cea6f14f229ee867517fbb63f` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/proc/overloads/scalar_set.rs` | text | 4780 | 142 | `90d6193e36a964e9b431b3e7fd880ba0e07148b785767a0a51f8ba9bb1c615f6` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/proc/overloads/utils.rs` | text | 2751 | 89 | `cd9963947b5ce6317c8c9be8953ba4afda47931abffedc6b50326b9cb9f81d35` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/proc/terminator.rs` | text | 1808 | 53 | `1926c31091796e07aafbc6e89f5a87ef1b3809cc1937be8e28ddeef40b757399` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/proc/type_methods.rs` | text | 25992 | 696 | `2cdfb69fea0755f82e2bbd7066b6b99324c4ba515b9f32d09b5082866dad2715` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/proc/typifier.rs` | text | 37294 | 869 | `0636a33fcfeb7200d7647aaf406efe4e42109997a2c77d006f5582e6e2e21529` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/racy_lock.rs` | text | 1613 | 61 | `c484b8b9f4cad1669202fe68cf472f90279689b56b41830eb1487d3d24bac707` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/span.rs` | text | 15616 | 525 | `7293ab8481f4a6786e2cc43071174cf8656f228c76d3b25d6e6b25b6329e2abe` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/valid/analyzer.rs` | text | 66160 | 1571 | `112e78c7191419d0315d0a3fbb3e564419998c86174124b2d758d9caf05c67c1` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/naga-29.0.4/src/valid/compose.rs` | text | 4615 | 117 | `7c6e9336a1260cc3d1ee3b4b30ee1f5c0de7f72349c0af106d78d61a59e2b607` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/valid/expression.rs` | text | 68468 | 1527 | `20ad89180ec3a35d82e66ad2ab15e80e2da76515d562dd0d61421a3bfb7ffd0b` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/naga-29.0.4/src/valid/function.rs` | text | 94442 | 1933 | `d9c3eaf0cd7b04c3ee7a72dcb7fac215492380252bf7a8a0c3ca09a15e5c18b6` | third-party dependency, immutable |
| `vendor/naga-29.0.4/src/valid/handles.rs` | text | 44759 | 1177 | `297d7ed402c5ba75faf8ac955d009d3187c9f8fe3e981401270667a809f7272b` | third-party dependency, immutable; full scan markers: TODO=2 |
| `vendor/naga-29.0.4/src/valid/interface.rs` | text | 73388 | 1591 | `37f48be687b63c0157b3a6dea556beb226b6760aef37270372649b6b6e446efd` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/naga-29.0.4/src/valid/mod.rs` | text | 35423 | 907 | `1ea685f49d922ac33c42e02665843b865f319ea7ee0edd61dd169718d1cc3513` | third-party dependency, immutable; full scan markers: TODO=4 |
| `vendor/naga-29.0.4/src/valid/type.rs` | text | 42454 | 971 | `221dac6e9e577d62282d58cffa643259ff9911b0414910afd13dfa2fdd9f84e4` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/.cargo_vcs_info.json` | text | 108 | 6 | `f365f73a1e608349304582fe856b0166142962db447aa6fa31b01aaf2c998d19` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/.cargo-ok` | text | 7 | 1 | `afbf9d0f3560b0fd7795e81c42a0a79ee6b6fc67e064f77826aee642cad28d91` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/build.rs` | text | 1248 | 28 | `f5dd6d77198c8a1a5579b6b7f03d4b2478d1772d4488edd6bbcb629edd9e54ec` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/Cargo.lock` | text | 30613 | 1166 | `16409b34f2df21bdee65f6d74ed2cb4d22816919eba656aca2eca03ac3c1d488` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/Cargo.toml` | text | 5161 | 231 | `6fd5cd640735afef7d37c9aa66d0a8e4c5261628e453dd8ce403b922763e8c1f` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/Cargo.toml.orig` | text | 7223 | 199 | `f2aa9aac8f1434a7a001df69e566ebd35adbc08760105ab7d92143195c9fc7fb` | third-party dependency, immutable; full scan markers: TODO=2 |
| `vendor/wgpu-core-29.0.4/LICENSE.APACHE` | text | 10349 | 177 | `6d1d968fb225eca367cb7f0b8831ab012a35d92b547e945e17ef8e7b05c3e5cc` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/LICENSE.MIT` | text | 1099 | 22 | `2f388b63a5061c4e62e1bf8a1873fd6179cf9220183688a4f928e017fffb0f2a` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/as_hal.rs` | text | 12826 | 414 | `c26940732864216f60eab9d3e4deb1eeaea4ba6d129fcef8bfa293df7795bbe2` | third-party dependency, immutable; full scan markers: unsafe=26 |
| `vendor/wgpu-core-29.0.4/src/binding_model.rs` | text | 51806 | 1363 | `0fea661e2134a3842f1ac71e2140c8807135fdaba7f652f65e9301d6d65fd02f` | third-party dependency, immutable; full scan markers: unsafe=5, TODO=1 |
| `vendor/wgpu-core-29.0.4/src/command/allocator.rs` | text | 1818 | 53 | `8b4762120354db41203b1cbffeb7174046b6eca25f725efd27fb1a1b2737258c` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/wgpu-core-29.0.4/src/command/bind.rs` | text | 20900 | 535 | `26bd98930afbfdb5d853314561f3f57094d64e97d7318953df4f8f83e8137a94` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/command/bundle.rs` | text | 62477 | 1736 | `1205edb151c44578f21a445e7ae87b74f8dbc0ebc2953bcbc5541b4096824bb9` | third-party dependency, immutable; full scan markers: unsafe=28, TODO=5 |
| `vendor/wgpu-core-29.0.4/src/command/clear.rs` | text | 21736 | 548 | `1c173801deb972184046c195f7c25f1f5cbcc9bcdc9aaa2c64c126c3217e7aa7` | third-party dependency, immutable; full scan markers: unsafe=4, TODO=2 |
| `vendor/wgpu-core-29.0.4/src/command/compute_command.rs` | text | 1790 | 71 | `222049eb0d6b65723e677e42cada4d79828c215211c95d4e84d6bbfe85cdee2d` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/command/compute.rs` | text | 48965 | 1387 | `f4a7ac83f49e5281973b31850edfbb79cba61cd630de5c4a1a53d149682c2913` | third-party dependency, immutable; full scan markers: unsafe=19 |
| `vendor/wgpu-core-29.0.4/src/command/draw.rs` | text | 7308 | 165 | `c8956ccf658c0267a3346b1134df01815845a87ec9e7d51e5f4b8ebd868ed16c` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/command/encoder_command.rs` | text | 7450 | 187 | `37d2311bdce16d89d6c45508f40eac37059c59ac6637156a370e8a6659e19699` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/command/encoder.rs` | text | 2493 | 54 | `5142e4579d135c07306dec5cb30d85aee2714035efe2fc6a631abe14fa3bb433` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/command/ffi.rs` | text | 384 | 10 | `06949c4009122ecba5d1f9964abeabd0e04833f761915007bda2f4f5eabfe961` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/command/memory_init.rs` | text | 14757 | 361 | `8b952555e23d4c18709b119b600ab674409308e9b6cbd737bc35d4a0d8708e07` | third-party dependency, immutable; full scan markers: unsafe=2, TODO=1 |
| `vendor/wgpu-core-29.0.4/src/command/mod.rs` | text | 79427 | 2105 | `2e4c83aec16373906d5a552575340a0f2ec60c7c3ffeba47d7fec09959b4b164` | third-party dependency, immutable; full scan markers: unsafe=15, TODO=2 |
| `vendor/wgpu-core-29.0.4/src/command/pass.rs` | text | 12528 | 384 | `a77231b44629bbfc3c6278558c943d5df0e2cc2cb0785817d5b042419c36fe1a` | third-party dependency, immutable; full scan markers: unsafe=7 |
| `vendor/wgpu-core-29.0.4/src/command/query.rs` | text | 18514 | 531 | `68856308a6e3985c476c82146dfcfb7d68f54b82db2b750a1eb30fb3349d5b02` | third-party dependency, immutable; full scan markers: unsafe=7, TODO=1 |
| `vendor/wgpu-core-29.0.4/src/command/ray_tracing.rs` | text | 43039 | 1018 | `f23637dce1357c1ff5e84c9bd7af166cae4ae8ae322d5fc916c10fefb9be1b4d` | third-party dependency, immutable; full scan markers: unsafe=10 |
| `vendor/wgpu-core-29.0.4/src/command/render_command.rs` | text | 4713 | 144 | `c4398c49a6ff386242e88b8c8a5bac45edb083b8290366a495d7e775dc7586f0` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/wgpu-core-29.0.4/src/command/render.rs` | text | 148272 | 4035 | `77432dbf69fbb166d75047be914fd4be1c4258ef27c95a248676334e720baa68` | third-party dependency, immutable; full scan markers: unsafe=26, TODO=1 |
| `vendor/wgpu-core-29.0.4/src/command/timestamp_writes.rs` | text | 772 | 19 | `95d23c561bb4fa3015c939ecd67226cf8a2825ca4631d3da578423dabf1c404d` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/command/transfer.rs` | text | 58578 | 1537 | `b04b1e82781d752183fc270649d37ff29e50b5bf003f225cc8662964e04e6733` | third-party dependency, immutable; full scan markers: unsafe=4, TODO=1 |
| `vendor/wgpu-core-29.0.4/src/command/transition_resources.rs` | text | 4291 | 119 | `204e7b1f066abda476fe52688015b794e0ba86ba89003e1e08289e9c3f729d18` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/wgpu-core-29.0.4/src/conv.rs` | text | 8899 | 273 | `4839b3f270ee05ec4ffb515b387acd0d0f02488abf2f844c6657720527230fb0` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/device/bgl.rs` | text | 4029 | 126 | `1bb281caa4d96602cfbe49ebf2e76ad0ca0de000710355d1d5b22b75d9ae80e0` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/device/global.rs` | text | 78326 | 2126 | `7280be2b895577e24f967b50c3fb0278c88088ecf38f3f6929eef9c681d517e7` | third-party dependency, immutable; full scan markers: unsafe=12, TODO=2 |
| `vendor/wgpu-core-29.0.4/src/device/life.rs` | text | 16579 | 448 | `b6e2d5da35eb8ed0aaa5a05f3e863db71cb8e2056203e54475fae8b241892e14` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/wgpu-core-29.0.4/src/device/mod.rs` | text | 13797 | 384 | `4c8861d2cf18fa90d11f803f6a941b91a7bc7dadae86b52638a3a91454166d21` | third-party dependency, immutable; full scan markers: unsafe=4 |
| `vendor/wgpu-core-29.0.4/src/device/queue.rs` | text | 74792 | 1903 | `8218bec61a05c138804a41803965a3802922400d02662f52959d2f12d7354cd6` | third-party dependency, immutable; full scan markers: unsafe=20, TODO=7 |
| `vendor/wgpu-core-29.0.4/src/device/ray_tracing.rs` | text | 15092 | 406 | `42e486d406e00da4dc8fe3db28d6177390b457803db34a1272d77919938ab18c` | third-party dependency, immutable; full scan markers: unsafe=7 |
| `vendor/wgpu-core-29.0.4/src/device/resource.rs` | text | 216139 | 5276 | `0e09648294931607b75efcf7f1e82713973e72b4135b347359cc4872fe125f99` | third-party dependency, immutable; full scan markers: unsafe=48, TODO=6 |
| `vendor/wgpu-core-29.0.4/src/device/trace.rs` | text | 9081 | 288 | `63406b9f509628a5d66932af09be4b55ed9ce75d8109fda4898143870c09e653` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/device/trace/record.rs` | text | 34888 | 953 | `9481ea3195eff170ac76731ebba57dd1e54bb91a3707fc53d5550eb727bef62f` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/device/trace/replay.rs` | text | 1729 | 52 | `b52e96ded8ca501a61e9fa80d58253e715c03f474d9821ff08754b369cd3284b` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/error.rs` | text | 1756 | 65 | `21284ee2d8fe433d94da80e4c717f0aebd693a3c79fbf508f978540c4f72f75e` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/global.rs` | text | 2725 | 105 | `97f5f5dcbc886e1bcbedc845b977cc572054503011b4f0d4e21600448301258c` | third-party dependency, immutable; full scan markers: unsafe=4 |
| `vendor/wgpu-core-29.0.4/src/hash_utils.rs` | text | 638 | 15 | `8cca654616e9a5bb38933ddd0f7394dfcdd121f5e96b9bdab4a41ff39e0175e4` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/hub.rs` | text | 11299 | 262 | `9ecceb728b38d06efd27f24a4b9fdc3aafbae44f1303addd571c214c91b6f860` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/id.rs` | text | 10065 | 356 | `92d9d81803c9e3e567f748bcb9d374c6d429bfd75b94bf1533e3613bffc756e5` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/wgpu-core-29.0.4/src/identity.rs` | text | 5102 | 163 | `3dd1896119528ddf0b0514ff162ff4ddc3231b3e340d8187db5c9fce6bccb675` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/indirect_validation/dispatch.rs` | text | 17220 | 409 | `636be56b372a9d068045cc783fe6173d636b5432f2b49cdb4b4e89f442998a72` | third-party dependency, immutable; full scan markers: unsafe=9 |
| `vendor/wgpu-core-29.0.4/src/indirect_validation/draw.rs` | text | 38098 | 1038 | `91f1e2a6123abdf44b5aefbdd40732e9665ba0bf352f971acbaf5a21a9732a5f` | third-party dependency, immutable; full scan markers: unsafe=21 |
| `vendor/wgpu-core-29.0.4/src/indirect_validation/mod.rs` | text | 3283 | 110 | `a1b6898dabe2e1741c3d456e9ae8fef4ec516912ca33eaa08b9cb2a37bceb12e` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/wgpu-core-29.0.4/src/indirect_validation/utils.rs` | text | 2344 | 85 | `1f0f9a15391085c62e530e9f86d862383f3854a57cf738e526f52e6228b76ff2` | third-party dependency, immutable; full scan markers: unsafe=2 |
| `vendor/wgpu-core-29.0.4/src/indirect_validation/validate_draw.wgsl` | text | 3710 | 98 | `6717af23c491c1e7bcdcc071675b852729abb360134a70d2075ae885b831575f` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/init_tracker/buffer.rs` | text | 2261 | 63 | `eb421054f991a3c1ce1c1c8b0a0b908f8af1e14085d7a09402b42ff1044d1990` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/init_tracker/mod.rs` | text | 15452 | 434 | `ecda250d077c87026fcd43bcb60d557f9f842f805d74f263012740fdc6ac89ca` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/init_tracker/texture.rs` | text | 3966 | 113 | `085316114d371a5ddd847ab0bf5eb1d1b404c36c22d297161557cd0696add774` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/instance.rs` | text | 45305 | 1249 | `b7ceb9f85fcdd6a923a8aa3386cc26d1534dfab5712f1cd29530094cd536284b` | third-party dependency, immutable; full scan markers: unsafe=39, TODO=1 |
| `vendor/wgpu-core-29.0.4/src/lib.rs` | text | 7733 | 250 | `e5c764c0845bb87890c1b9a9c4b1e0d76a1606e32d2b57ddfb9e6b5704199431` | third-party dependency, immutable; full scan markers: unsafe=2 |
| `vendor/wgpu-core-29.0.4/src/lock/mod.rs` | text | 1907 | 56 | `0b90ada45214ec2d5eda6e1fa2b11bc7a9752624ff500738071d91356ec1ddd8` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/lock/observing.rs` | text | 16394 | 504 | `4df935343488db07eea0b4d36176c75ad514efaa39cd063ac6bdb1c08bfe41dc` | third-party dependency, immutable; full scan markers: unsafe=4 |
| `vendor/wgpu-core-29.0.4/src/lock/rank.rs` | text | 6623 | 164 | `be41a2e30dbcf7fc70e3a69d9c885caa29a79fd0bdf3d16aeed69f8a32bae3df` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/lock/ranked.rs` | text | 13420 | 412 | `617e817fc65344c3c85528314240af3773b4d76b5165ae6654129170e3863402` | third-party dependency, immutable; full scan markers: unsafe=3 |
| `vendor/wgpu-core-29.0.4/src/lock/vanilla.rs` | text | 4212 | 152 | `4a16bcbf611e9e96a6a451c2ce02c4406b35f169504bfb21e65f2e850dad0f72` | third-party dependency, immutable; full scan markers: unsafe=2 |
| `vendor/wgpu-core-29.0.4/src/pipeline_cache.rs` | text | 23461 | 542 | `386132331cb4b52f8a1267cff98c8fbb12d3c87236a587ae23412c6e483c16ea` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/wgpu-core-29.0.4/src/pipeline.rs` | text | 33708 | 854 | `1a5872dfb313f2d6d72d5d14ec02e48606f87cd155686b1dd2e9021b0c8c5c4d` | third-party dependency, immutable; full scan markers: unsafe=8 |
| `vendor/wgpu-core-29.0.4/src/pool.rs` | text | 10793 | 310 | `415f7c949d0008b5d107020e6ee3337a9bd66ff35d14275ae8191e565d699a24` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/present.rs` | text | 15488 | 424 | `5e9d557d42f0143463d2fb0dacbcf539b455d256c32de20493d9a708f99d62ce` | third-party dependency, immutable; full scan markers: unsafe=4 |
| `vendor/wgpu-core-29.0.4/src/ray_tracing.rs` | text | 16243 | 449 | `81740c98c445d22914ebd5f0903691d80f3f1ed7ac483e79275badf9ea53c7cd` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/registry.rs` | text | 4634 | 153 | `be78fd3890d53225527e21f1baa019afa0f027e76d7829ffd9f7579923aee95e` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/resource.rs` | text | 90575 | 2439 | `073b053b54e337aa48bf30e9e7d6074b2d17cb3a524e37a0ddacf0e54c0e6f17` | third-party dependency, immutable; full scan markers: unsafe=46, TODO=1 |
| `vendor/wgpu-core-29.0.4/src/scratch.rs` | text | 1452 | 46 | `1ceeb8d3d8acc7b697c3d048a89721eb0053e60edf7a44d76e9a660f0223ca78` | third-party dependency, immutable; full scan markers: unsafe=3 |
| `vendor/wgpu-core-29.0.4/src/snatch.rs` | text | 6470 | 201 | `ca2d077034d41fd56d8b0c64dcee1f3a50dc833946a8ce04a46e7f0a09f7b899` | third-party dependency, immutable; full scan markers: unsafe=9 |
| `vendor/wgpu-core-29.0.4/src/storage.rs` | text | 4075 | 145 | `c1ad06448b267f1e77c08f456bc71aab091e231f86876526c039817245c7c40f` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/timestamp_normalization/common.wgsl` | text | 4333 | 143 | `d9503cce8068e39c4d4e9dfe23d1f6c194d4f0d8add8ce3cea7aa7ad0b8c57d9` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/timestamp_normalization/mod.rs` | text | 16788 | 428 | `00dabb4bdeefc71bac2aa280a31d3899e1cffdf8d131be8625e306f61533279f` | third-party dependency, immutable; full scan markers: unsafe=7 |
| `vendor/wgpu-core-29.0.4/src/timestamp_normalization/timestamp_normalization.wgsl` | text | 1264 | 42 | `13b9c703dbafd988b6b22d13e2e7b9c76a3bf607e368dab3403bed5505456eea` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/track/blas.rs` | text | 1788 | 60 | `822f431ce144c049b8b2ad62fb9ff5f5cca03c9d0945287bd0f18137d19adeb8` | third-party dependency, immutable; full scan markers: unsafe=2 |
| `vendor/wgpu-core-29.0.4/src/track/buffer.rs` | text | 27713 | 825 | `860d8cb7bd892121f938edd71d81422b581f765c6e6db24350b70c63bc1be0fc` | third-party dependency, immutable; full scan markers: unsafe=45 |
| `vendor/wgpu-core-29.0.4/src/track/metadata.rs` | text | 7949 | 226 | `8cc020b5e28c596f704c2d4e4509f2e41427e82ebd4e3c70ec48bbf585e45194` | third-party dependency, immutable; full scan markers: unsafe=12 |
| `vendor/wgpu-core-29.0.4/src/track/mod.rs` | text | 26501 | 706 | `207e24e78c239ee190fde5abc8554d517564288548f01964a8f21ae62f6933bb` | third-party dependency, immutable; full scan markers: unsafe=8 |
| `vendor/wgpu-core-29.0.4/src/track/range.rs` | text | 6904 | 207 | `84505ab8977f9bbd249fa34f5303df18714bdee6f086f7de5304cc58f0ef9c95` | third-party dependency, immutable; full scan markers: TODO=3 |
| `vendor/wgpu-core-29.0.4/src/track/stateless.rs` | text | 1011 | 37 | `575db717ef29a3097e369ef18c4aaa82a96e61704e9af0147763b1d81d7075cc` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/wgpu-core-29.0.4/src/track/texture.rs` | text | 57653 | 1560 | `044393123069f80b646e374953c19272f740636b5dc4315b8508c1e311230f43` | third-party dependency, immutable; full scan markers: unsafe=89 |
| `vendor/wgpu-core-29.0.4/src/validation.rs` | text | 73600 | 1749 | `8e94ff501c078143ad6fd28d17078868c9f4288c9a07d3b3270429864da5eb5a` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/validation/shader_io_deductions.rs` | text | 6218 | 177 | `31954fd028cf39273618e331914e8c1f74bdd2e35c691b0520d073c4793e5135` | third-party dependency, immutable |
| `vendor/wgpu-core-29.0.4/src/weak_vec.rs` | text | 1921 | 67 | `444bc291f04874414ac265528c3e3a439643ea233c8f49bff0bd588809269ab9` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/.cargo_vcs_info.json` | text | 107 | 6 | `4b29ced79c92e34526d27cc5a8bd9369b8926a834a40791d463414af43366cec` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/.cargo-ok` | text | 7 | 1 | `afbf9d0f3560b0fd7795e81c42a0a79ee6b6fc67e064f77826aee642cad28d91` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/build.rs` | text | 1727 | 33 | `5f883947317e911b4ac6e18fb880a43564ba7b1bc3103e1764f1436240e9bf6e` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/Cargo.lock` | text | 67141 | 2513 | `19751c5ec2c4af54be439d9a185903c308e9de1bc39fcc9e4d1ff1e6e0fb8179` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/Cargo.toml` | text | 12078 | 522 | `d416db36ca10a0c2bb8064eae1d158a98de53ba64055f9f5211110e1d53955f2` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/Cargo.toml.orig` | text | 12470 | 356 | `751a0237c8c4e415a9904351e7930657ea0009444f0e30d109ef89c965c6e8fa` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/examples/halmark/main.rs` | text | 34557 | 919 | `b4f4380d1140464b955f249256ba765377f99b11fcb4acdb8e0e0279b486fe14` | third-party dependency, immutable; full scan markers: unsafe=36 |
| `vendor/wgpu-hal-29.0.4/examples/halmark/shader.wgsl` | text | 1204 | 51 | `f4bbeaaa9c5ebc426c589a3931e64088ad9940819f26c6069ff0e6fed07e9d2c` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/examples/raw-gles.em.html` | text | 446 | 16 | `b0bacaa51e6cacaa00bb87e1e7f1d5331133255dbcc7edaaa30d6dbf67ba518b` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/examples/raw-gles.rs` | text | 14817 | 397 | `7e0271d5d5b774c50c9df9d1738b2dceea5a0dcb90dc02a8930c0d9aceed6a7c` | third-party dependency, immutable; full scan markers: unsafe=11 |
| `vendor/wgpu-hal-29.0.4/examples/ray-traced-triangle/main.rs` | text | 45671 | 1224 | `f89d19edea1b3e247da53c194ba205a9c832d949b959330619c284038d7c6bab` | third-party dependency, immutable; full scan markers: unsafe=41 |
| `vendor/wgpu-hal-29.0.4/examples/ray-traced-triangle/shader.wgsl` | text | 1341 | 39 | `3a321a5cff188af33399a9b61565467bbdf94fae0c3cbc40811d1de716cc5e0b` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/LICENSE.APACHE` | text | 10349 | 177 | `6d1d968fb225eca367cb7f0b8831ab012a35d92b547e945e17ef8e7b05c3e5cc` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/LICENSE.MIT` | text | 1099 | 22 | `2f388b63a5061c4e62e1bf8a1873fd6179cf9220183688a4f928e017fffb0f2a` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/PATCHES.md` | text | 4876 | 79 | `8b3e28f1eada6a34d09d801edbcfa8603c3829e2dd8a9fef6d76bf2c86cacd65` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/README.md` | text | 5412 | 121 | `f013dde4920ef6503a550f8d8b37f246d119c004989a28e2c080307b19774220` | third-party dependency, immutable; full scan markers: unsafe=2 |
| `vendor/wgpu-hal-29.0.4/src/auxil/dxgi/conv.rs` | text | 12771 | 296 | `da4da0775b45d6e2867f19c43aa468ae649a09bd2c5931847aefb480a5b88617` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/src/auxil/dxgi/exception.rs` | text | 3623 | 98 | `8611c06da0674d19d2c112ca4bf6e4fe74ac8ca596f915d762208b810b7205f9` | third-party dependency, immutable; full scan markers: unsafe=4 |
| `vendor/wgpu-hal-29.0.4/src/auxil/dxgi/factory.rs` | text | 6397 | 182 | `612c38833f1c0b66b8624a05630e94f20ff84f2b96996b3957f327b3c370d5e8` | third-party dependency, immutable; full scan markers: unsafe=3 |
| `vendor/wgpu-hal-29.0.4/src/auxil/dxgi/mod.rs` | text | 100 | 7 | `76207c529774528df65e639dc9169b2f378ef8e287d61093b6f28628d10737b1` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/src/auxil/dxgi/name.rs` | text | 853 | 25 | `df60343327782f72bdf7c4795f03469854f964577b13b0aa24be2a24298f852d` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/wgpu-hal-29.0.4/src/auxil/dxgi/result.rs` | text | 1088 | 29 | `e7a9dfb48d8ef8cbe58b28b1ace5caf7818ee50505ba3220bb0509e66ae469b7` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/src/auxil/dxgi/time.rs` | text | 3880 | 98 | `e8a4dd05d92686b5742ef4e4b8ab8634e0436fc6569f8c83a562fafaab824c9e` | third-party dependency, immutable; full scan markers: unsafe=5 |
| `vendor/wgpu-hal-29.0.4/src/auxil/mod.rs` | text | 8470 | 232 | `51fd452a8eccb64d8aeb76c6f501b2cd7d4a5c922a85762607a888773ae0e409` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/src/auxil/renderdoc.rs` | text | 5181 | 147 | `6a970bb84c65c7207e3be921cafce45b4aa9dbc7ca538508ae4a866cf8af0082` | third-party dependency, immutable; full scan markers: unsafe=13, TODO=1 |
| `vendor/wgpu-hal-29.0.4/src/dx12/adapter.rs` | text | 63686 | 1474 | `154467c3f112dab91d03040ac47879f9c7b29ea983f342883fbd9c4811b5e6b6` | third-party dependency, immutable; full scan markers: unsafe=39, TODO=2 |
| `vendor/wgpu-hal-29.0.4/src/dx12/command.rs` | text | 76159 | 1892 | `c6147bd5abcae213e252c30e2cfccca1ad39b7b6b071f5f844a1da1f0bc55aa9` | third-party dependency, immutable; full scan markers: unsafe=173, TODO=3 |
| `vendor/wgpu-hal-29.0.4/src/dx12/composited.rs` | text | 12125 | 310 | `2672675be9fc623d38729b1c7f9bee43749b16a41f3b2feee066b6d2ad0e4f11` | third-party dependency, immutable; full scan markers: unsafe=34 |
| `vendor/wgpu-hal-29.0.4/src/dx12/conv.rs` | text | 19359 | 454 | `a33698bb0324179cfb66edce6e932affeb38e752079a28f0300d45a35f70ea1f` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/src/dx12/dcomp.rs` | text | 4261 | 124 | `a38ee0dc46fa12aaf4fa603156ebfe9f4a818a6a4b5b5f38c6fdf1057bc5aac6` | third-party dependency, immutable; full scan markers: unsafe=8 |
| `vendor/wgpu-hal-29.0.4/src/dx12/descriptor.rs` | text | 11626 | 345 | `c2fa661d3de575f4f97b679065ae8921787eac62ee2b7101d3f8e0bdfbb988b9` | third-party dependency, immutable; full scan markers: unsafe=14 |
| `vendor/wgpu-hal-29.0.4/src/dx12/device_creation.rs` | text | 6951 | 177 | `88c6f0ed679d14278c0939b47b1127f623746ebdd41db640019cd7425514027b` | third-party dependency, immutable; full scan markers: unsafe=5 |
| `vendor/wgpu-hal-29.0.4/src/dx12/device.rs` | text | 118406 | 2732 | `54d74a39b47d28ed91d083fe646089a80687e785c5203843d1fcceb1a3c8365a` | third-party dependency, immutable; full scan markers: unsafe=94, TODO=5 |
| `vendor/wgpu-hal-29.0.4/src/dx12/instance.rs` | text | 7837 | 189 | `faf6bbccc80f3b1efc3047a9ec2df025631229c3944ac02556a5c68d078b7786` | third-party dependency, immutable; full scan markers: unsafe=4 |
| `vendor/wgpu-hal-29.0.4/src/dx12/mod.rs` | text | 62464 | 1769 | `0a33cb36f8a0c9d0281e43d545d3e0d85fecdecdb84633b10a8769ead9bc4356` | third-party dependency, immutable; full scan markers: unsafe=117, TODO=4 |
| `vendor/wgpu-hal-29.0.4/src/dx12/pipeline_desc.rs` | text | 15053 | 345 | `3b27c472d43cf9dfdf332ee0733c0e1e9159029e464aa4015f4f59f642e04064` | third-party dependency, immutable; full scan markers: unsafe=33 |
| `vendor/wgpu-hal-29.0.4/src/dx12/sampler.rs` | text | 10521 | 262 | `c34dd7653ade1ed33a4eb2dc1b5e615fbf30df8aee2c83fbcbc5e59dc24ad700` | third-party dependency, immutable; full scan markers: unsafe=6 |
| `vendor/wgpu-hal-29.0.4/src/dx12/shader_compilation.rs` | text | 14128 | 448 | `4ee22856c3e58539f11cb89dae2938fcfcb85a1996e9316ca3186c31ceed01ee` | third-party dependency, immutable; full scan markers: unsafe=16 |
| `vendor/wgpu-hal-29.0.4/src/dx12/suballocation.rs` | text | 26765 | 683 | `cdb9397cf5ce4c5b20bc6923f1cb83282b4981ad6932a255c76c256fbe8d5016` | third-party dependency, immutable; full scan markers: unsafe=9, TODO=1 |
| `vendor/wgpu-hal-29.0.4/src/dx12/types.rs` | text | 1244 | 40 | `a3d6a478f7a030ae82c1799c6503605cc58696ddf84fcc227e939e4c87ebe97f` | third-party dependency, immutable; full scan markers: unsafe=4 |
| `vendor/wgpu-hal-29.0.4/src/dx12/view.rs` | text | 16007 | 348 | `8b26a66d07975bbb9a04e2dfcf91803e509f6ccd4e016ef9a1e6365d5c58f19c` | third-party dependency, immutable; full scan markers: unsafe=4 |
| `vendor/wgpu-hal-29.0.4/src/dynamic/adapter.rs` | text | 2522 | 82 | `f9db2502ed6e8213c0e9be744cf56e98b9ea717e50bf4d8c6c3c5f1cf8d69a7b` | third-party dependency, immutable; full scan markers: unsafe=12 |
| `vendor/wgpu-hal-29.0.4/src/dynamic/command.rs` | text | 25274 | 762 | `c43f9b306af4174229cb48e326248800d6c5bb0deadbcb65b4cb5870e17449c0` | third-party dependency, immutable; full scan markers: unsafe=147, TODO=1 |
| `vendor/wgpu-hal-29.0.4/src/dynamic/device.rs` | text | 21140 | 559 | `2b9fb9c2c066f2b9c91da130ebb8cc64bbf9a440fee8aaaf6f4899a7ee2c5b81` | third-party dependency, immutable; full scan markers: unsafe=126 |
| `vendor/wgpu-hal-29.0.4/src/dynamic/instance.rs` | text | 2313 | 71 | `6dbe3f15b7d31df2f6b89d84cde5293bebbce5d5390641ce3f9e96b3fac3f608` | third-party dependency, immutable; full scan markers: unsafe=6 |
| `vendor/wgpu-hal-29.0.4/src/dynamic/mod.rs` | text | 8519 | 222 | `fc988b899cf62eface08f54f9eda15ae9433023ac3d81e10e5d1558820689ea0` | third-party dependency, immutable; full scan markers: unsafe=3 |
| `vendor/wgpu-hal-29.0.4/src/dynamic/queue.rs` | text | 1887 | 57 | `b0ef823c41c73be44968c59209c029b969c8bbf2450c6fc0ce54cf411a1f803f` | third-party dependency, immutable; full scan markers: unsafe=9 |
| `vendor/wgpu-hal-29.0.4/src/dynamic/surface.rs` | text | 2194 | 73 | `8600cf94db0973f4a56fa06039c7886213643f442da616d5d7e050b9dd2ab692` | third-party dependency, immutable; full scan markers: unsafe=12 |
| `vendor/wgpu-hal-29.0.4/src/gles/adapter.rs` | text | 57819 | 1367 | `8e8646c53fe70f9d5db0795285f591e956004118eae4679f69db6b0e22ede914` | third-party dependency, immutable; full scan markers: unsafe=79, TODO=5 |
| `vendor/wgpu-hal-29.0.4/src/gles/command.rs` | text | 49649 | 1298 | `16dbb87f81791c2c9d6e3121f97b18c04122424afede98df48a560955012dcc9` | third-party dependency, immutable; full scan markers: unsafe=53, TODO=2 |
| `vendor/wgpu-hal-29.0.4/src/gles/conv.rs` | text | 20666 | 431 | `0ba5a31f6de795b92f1dd12979e4e8c7f39c30726c5238b4d10a0bd5c359c23a` | third-party dependency, immutable; full scan markers: TODO=2 |
| `vendor/wgpu-hal-29.0.4/src/gles/device.rs` | text | 66823 | 1678 | `11567f4b82335122f364c2810cf9c75e512a0aefa0fa500eee7820801fa55338` | third-party dependency, immutable; full scan markers: unsafe=130, TODO=4 |
| `vendor/wgpu-hal-29.0.4/src/gles/egl.rs` | text | 55894 | 1461 | `701725475cc65b891bdd43231cc1f72b99bd3cbe008d387283d6d9a2d18771e8` | third-party dependency, immutable; full scan markers: unsafe=66, TODO=5 |
| `vendor/wgpu-hal-29.0.4/src/gles/emscripten.rs` | text | 1009 | 27 | `13cb126fdd83c714128253f914925d1589cda1a90fa29d2916395405181ed0d6` | third-party dependency, immutable; full scan markers: unsafe=2 |
| `vendor/wgpu-hal-29.0.4/src/gles/fence.rs` | text | 4958 | 169 | `46ccc51306560036b1eeee797acaae679a527587213b3d02563b63016dc3fc37` | third-party dependency, immutable; full scan markers: unsafe=7 |
| `vendor/wgpu-hal-29.0.4/src/gles/mod.rs` | text | 34433 | 1141 | `479e0074b7f0b9c8015f5db62c757cc5ea9a4847a9130b199b9def118e4b87f8` | third-party dependency, immutable; full scan markers: unsafe=18, TODO=2 |
| `vendor/wgpu-hal-29.0.4/src/gles/queue.rs` | text | 89344 | 1964 | `4662629dc8871b4cfd7a8ac187569db7bc6562b9dde140080b834e2f1c868487` | third-party dependency, immutable; full scan markers: unsafe=240, TODO=2 |
| `vendor/wgpu-hal-29.0.4/src/gles/shaders/clear.frag` | text | 189 | 8 | `29ce6d9f41f94d236efe3409c96e8b4018b13b2acbd9c1884f8239e18cc6f504` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/src/gles/shaders/clear.vert` | text | 217 | 9 | `bd523bb37b1c5161479cb19fc58160c871d6dfa7b0075fc5792c09d1bf5c3dcd` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/src/gles/shaders/srgb_present.frag` | text | 530 | 16 | `66aeac34f56af7b25ec9aa0134812967d64f4f11c628f71bfa4e697a4616fb74` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/src/gles/shaders/srgb_present.vert` | text | 419 | 18 | `d1889cc144d349bb3cbfb7773e197a38ca7b1ecb906e5beb973e4f0d28379e24` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/src/gles/web.rs` | text | 17020 | 454 | `06d05a100a2d62efb138daf266ad36702d6b1e45b104cc50acb187e80f932f6d` | third-party dependency, immutable; full scan markers: unsafe=59, TODO=1 |
| `vendor/wgpu-hal-29.0.4/src/gles/wgl.rs` | text | 31153 | 901 | `7e955d06929e0a5c946d40a183e44343a6f760eabf8a8a4fccd5e759278aeeff` | third-party dependency, immutable; full scan markers: unsafe=79, TODO=1 |
| `vendor/wgpu-hal-29.0.4/src/lib.rs` | text | 109804 | 2853 | `d80fa7b04861bff9ccfb7c19d36ef85930005675d28558613af223004409c16b` | third-party dependency, immutable; full scan markers: unsafe=111, TODO=7 |
| `vendor/wgpu-hal-29.0.4/src/metal/adapter.rs` | text | 72690 | 1579 | `2f875ba9d7f75a0b571e2e950128f690ea2d2075809dfdeb18d3ae69849a5699` | third-party dependency, immutable; full scan markers: unsafe=6, TODO=2 |
| `vendor/wgpu-hal-29.0.4/src/metal/command.rs` | text | 78748 | 1917 | `8c148c11ac75e5ea3e8e8c31f7021f07f124072fe052606b0a67254290d87938` | third-party dependency, immutable; full scan markers: unsafe=114, TODO=3 |
| `vendor/wgpu-hal-29.0.4/src/metal/conv.rs` | text | 19286 | 488 | `6cfbfe0f66272cedf1d16c711b8ecb577582829d68e78e9c144748918f1d1c8d` | third-party dependency, immutable; full scan markers: unsafe=6 |
| `vendor/wgpu-hal-29.0.4/src/metal/device.rs` | text | 91287 | 2029 | `ca1d25ee9a2e195e85295466d83282eae394a5355b5548c914ee5a7ee45df483` | third-party dependency, immutable; full scan markers: unsafe=76, TODO=6 |
| `vendor/wgpu-hal-29.0.4/src/metal/library_from_metallib.rs` | text | 1782 | 49 | `ed41bf1a502e43bef5e403159bacba2e6b12bf656a3ea60795ace95d45a2076b` | third-party dependency, immutable; full scan markers: unsafe=3 |
| `vendor/wgpu-hal-29.0.4/src/metal/mod.rs` | text | 37825 | 1172 | `17d7bf87c745df641e4fead2fbe03d6ee095aba34c841fce94c8859c66390111` | third-party dependency, immutable; full scan markers: unsafe=49, TODO=2 |
| `vendor/wgpu-hal-29.0.4/src/metal/surface.rs` | text | 7776 | 196 | `2e6bb2f022c829cb1a91cb6a73855e9d311be27d0520a8f729a9c71d02d86271` | third-party dependency, immutable; full scan markers: unsafe=6, TODO=1 |
| `vendor/wgpu-hal-29.0.4/src/metal/time.rs` | text | 1043 | 39 | `c3c1b44a6c01371e6a450d32826339b11c64648818043ae60658ee1f1d5e9d0a` | third-party dependency, immutable; full scan markers: unsafe=2 |
| `vendor/wgpu-hal-29.0.4/src/noop/buffer.rs` | text | 3530 | 89 | `18c345fdec4a86fa65ae31b27ed27d2851bfd71777b5ec9d7630ee6a4c84d7a2` | third-party dependency, immutable; full scan markers: unsafe=4 |
| `vendor/wgpu-hal-29.0.4/src/noop/command.rs` | text | 9880 | 337 | `c289a9fa7e4134ce03ba476dc29c8ecbfab9ff80e57f96c3e7ed8ac20278d852` | third-party dependency, immutable; full scan markers: unsafe=56, TODO=3 |
| `vendor/wgpu-hal-29.0.4/src/noop/mod.rs` | text | 17805 | 508 | `0b1e64273863b9d5c3ff309112efdd9b17edd639a6a9246a097c8f969d74d51f` | third-party dependency, immutable; full scan markers: unsafe=56 |
| `vendor/wgpu-hal-29.0.4/src/validation_canary.rs` | text | 1294 | 40 | `8a2362b3967ddbffcab6f887b874e898391cd0b8cbb4c2c90035ef89d2bea41b` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/src/vulkan/adapter.rs` | text | 150496 | 3388 | `cb8d3767b25437432af5252624053b1b749f8c85e570623bd1133d13cfe529e4` | third-party dependency, immutable; full scan markers: unsafe=25, TODO=8 |
| `vendor/wgpu-hal-29.0.4/src/vulkan/command.rs` | text | 52739 | 1403 | `f7bac859fb0c2ea10f4caf9ab1b3bbbf37c7689712079f74f9b81478e50d5b4a` | third-party dependency, immutable; full scan markers: unsafe=115, TODO=1 |
| `vendor/wgpu-hal-29.0.4/src/vulkan/conv.rs` | text | 43349 | 1038 | `b226806d8062a313cce3fb17c4201d252d56f51a25006c95b52aaaa20b2b7035` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/wgpu-hal-29.0.4/src/vulkan/device.rs` | text | 113840 | 2827 | `467b5dc4b4223dc60129600c6cf7626ff1b90f1ff4f7e68e575daecf7791e4f4` | third-party dependency, immutable; full scan markers: unsafe=136, TODO=2 |
| `vendor/wgpu-hal-29.0.4/src/vulkan/drm.rs` | text | 6374 | 167 | `16e57b8fce19a0abb6c146a76e7cbda35cab321dbaf88a96ac855a0cffb54892` | third-party dependency, immutable; full scan markers: unsafe=9 |
| `vendor/wgpu-hal-29.0.4/src/vulkan/instance.rs` | text | 42353 | 1045 | `d835e304cad726dc346263fbb74e36f9b7a4a87d2f0f0d53741c2eac8a46867a` | third-party dependency, immutable; full scan markers: unsafe=45, TODO=2 |
| `vendor/wgpu-hal-29.0.4/src/vulkan/mod.rs` | text | 54918 | 1558 | `1e7794b4e945bcb15055f5701c9e09b400e6cd9740983409e1c8c00e7c1cd244` | third-party dependency, immutable; full scan markers: unsafe=28, TODO=1 |
| `vendor/wgpu-hal-29.0.4/src/vulkan/sampler.rs` | text | 7130 | 178 | `4faaf5f1e290138a4877378960c3866bf219d1ed3c7f1ef2bfb5879105d2b3f6` | third-party dependency, immutable; full scan markers: unsafe=4 |
| `vendor/wgpu-hal-29.0.4/src/vulkan/semaphore_list.rs` | text | 6812 | 196 | `df941e5a05acf62d9ea24ae5d134914b5610090a0ea878c31abd7235989f7923` | third-party dependency, immutable |
| `vendor/wgpu-hal-29.0.4/src/vulkan/swapchain/mod.rs` | text | 4284 | 108 | `9295159fe9b2eff43accf607b3fbc19267a061d955a96417d04bdfb5329acf3f` | third-party dependency, immutable; full scan markers: unsafe=7 |
| `vendor/wgpu-hal-29.0.4/src/vulkan/swapchain/native.rs` | text | 37558 | 904 | `018ddef38cf54f3b1f4bf8549ab95df47568d03ca270b6d80f94c8e45b238cc3` | third-party dependency, immutable; full scan markers: unsafe=28, TODO=4 |
| `vendor/winit-0.30.13/.cargo_vcs_info.json` | text | 99 | 6 | `896be1ea1ef45b661fab2f60e7a04beeadbebcb83717852a2e281bf1566173ab` | third-party dependency, immutable |
| `vendor/winit-0.30.13/.cargo-ok` | text | 7 | 1 | `afbf9d0f3560b0fd7795e81c42a0a79ee6b6fc67e064f77826aee642cad28d91` | third-party dependency, immutable |
| `vendor/winit-0.30.13/build.rs` | text | 1031 | 28 | `a251891d057b24804250300d925fa1e321b27ffe97e822c94cfe40c73ce97eff` | third-party dependency, immutable |
| `vendor/winit-0.30.13/Cargo.lock` | text | 58490 | 2188 | `f75dcf7e7d7dd6ff6cf1ddcb9b8c0609ab3365bab45d8b7691a2695006a54a13` | third-party dependency, immutable |
| `vendor/winit-0.30.13/Cargo.toml` | text | 14277 | 554 | `26c40e3d0f17c8b8321aceb975e3ab9ebb9976f08b1cac5d360578844bf2005e` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/winit-0.30.13/Cargo.toml.orig` | text | 10222 | 379 | `869ac90d144d45684888fc6fb43b450c02da75bb44d2394fd1d32f14c7af301f` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/winit-0.30.13/docs/res/ATTRIBUTION.md` | text | 580 | 12 | `352b05eb7a3fe529aa77873fe8806b1ca8f0ed44a774ae1a17512dbf41e34122` | third-party dependency, immutable |
| `vendor/winit-0.30.13/docs/res/keyboard_left_shift_key.svg` | text | 74680 | 1 | `c490cbbd7a0bd7de65d2ae46c074678dc8dd03da76e634996b58e76bef4d9551` | third-party dependency, immutable |
| `vendor/winit-0.30.13/docs/res/keyboard_numpad_1_key.svg` | text | 74682 | 1 | `2892b7039b857875fbfa71a2bbedaa245b92b060aedff71a79a3c555e2fef11c` | third-party dependency, immutable |
| `vendor/winit-0.30.13/docs/res/keyboard_right_shift_key.svg` | text | 74679 | 1 | `0d585a96f7ef3d06b1609c26d6c836b40bef823fb5337dbb661419bf9bc57929` | third-party dependency, immutable |
| `vendor/winit-0.30.13/docs/res/keyboard_standard_1_key.svg` | text | 74681 | 1 | `2fc962bb17eeb482dc79cef05b16937d1096d0d25a784c1c27150540437f3e9a` | third-party dependency, immutable |
| `vendor/winit-0.30.13/examples/child_window.rs` | text | 3909 | 89 | `e6785944196e38a4b8e37b4815995814757f05494037fd21d32954d47a428686` | third-party dependency, immutable; full scan markers: unsafe=2 |
| `vendor/winit-0.30.13/examples/control_flow.rs` | text | 4775 | 149 | `16b6c47a7ccb30ba7022e215dfdc4d4ea84dccacfa275508eb190f4b86d46211` | third-party dependency, immutable |
| `vendor/winit-0.30.13/examples/data/cross.png` | binary | 159 | — | `4db9fec917c6cb3196872073e4168d28c4f3e0ad04c5c41865407088abf279e4` | third-party dependency, immutable; header=89-50-4E-47 |
| `vendor/winit-0.30.13/examples/data/cross2.png` | binary | 129 | — | `fbeeb71e5d6f24898017739d088acefb522d85108a6f1f96183e60e6b4b1f6e6` | third-party dependency, immutable; header=89-50-4E-47 |
| `vendor/winit-0.30.13/examples/data/gradient.png` | binary | 229 | — | `8f80c21867a59959b84f9ced19ff3aba7bf4e1cf0e2c24dea2c8465c8705c7ca` | third-party dependency, immutable; header=89-50-4E-47 |
| `vendor/winit-0.30.13/examples/data/icon.png` | binary | 2950 | — | `4340d72fb8b5d95a10e3b2c02230f1060dff0950a137bd1d830c63dbc020dd45` | third-party dependency, immutable; header=89-50-4E-47 |
| `vendor/winit-0.30.13/examples/pump_events.rs` | text | 2510 | 81 | `b486d269797d1b2fc1b905bf536a895f5c9190e476a4e1557f216e87c095a1bd` | third-party dependency, immutable |
| `vendor/winit-0.30.13/examples/run_on_demand.rs` | text | 3476 | 100 | `002438ee68ff1e103702125fb62a6f5e63d47c4cd7728ff931423cec2aeaadb4` | third-party dependency, immutable |
| `vendor/winit-0.30.13/examples/util/fill.rs` | text | 4294 | 118 | `d2e0b931068fa805e810e6600a351534de82fa7dd3eb5401578d711eabce0612` | third-party dependency, immutable; full scan markers: unsafe=2 |
| `vendor/winit-0.30.13/examples/util/tracing.rs` | text | 719 | 26 | `683ce0239a8e280bca8b83cedfe4c3d444d4a345c907a81b383f6954cad4abe5` | third-party dependency, immutable |
| `vendor/winit-0.30.13/examples/window.rs` | text | 40868 | 1111 | `c19c048a7c2fb24ec2a80c0bfeed9e856ab4cd4044296a4b0a71d97343da7f45` | third-party dependency, immutable; full scan markers: unsafe=1, TODO=1 |
| `vendor/winit-0.30.13/examples/x11_embed.rs` | text | 2320 | 70 | `3dea3340ee3be7ce55a67a9d7e5334650c2b117505be0a1846d65c1cbff2f727` | third-party dependency, immutable |
| `vendor/winit-0.30.13/FEATURES.md` | text | 15582 | 249 | `33423725bf609e7d0ce7d187dd6db1416e4ad99e52719217cb4205fd8bd9e150` | third-party dependency, immutable |
| `vendor/winit-0.30.13/LICENSE` | text | 11523 | 201 | `de556eb1415648cc1bba68d1e602d8a54e3e5b3592770df34d863449e8f0303c` | third-party dependency, immutable |
| `vendor/winit-0.30.13/PATCHES.md` | text | 470 | 10 | `487eeafca1eec23697ee5420d944eb3c4111ad9cd90d1857a0baedd540f6c372` | third-party dependency, immutable |
| `vendor/winit-0.30.13/README.md` | text | 2957 | 71 | `7936a7eb7925857bce5c6e0aa8999dc8ba049fa7210eae029133dbc280d7be76` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/application.rs` | text | 14474 | 340 | `c0451b8b1d319cb2d908e3babdaf4969c52b76c4c5540bd6f0eb55eb03e6729a` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/mod.rs` | text | 1725 | 78 | `303fa79cc738041c6e444723f0302753a3bbeacc366a3eb2eed20a5403f381a4` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/unreleased.md` | text | 1233 | 42 | `fc03e7faaee43d368e69d6041e81937cccb44e01404d07df1afa51272c54607c` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.10.md` | text | 1143 | 14 | `d28259ee35981f178c938cb5c21e0909c1a06dcee7c355a84c9f9517e964e2ba` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.11.md` | text | 1658 | 28 | `615330fe0b33bffebf06716713915053fa2fc2fca15b617680c6d33dcceef973` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.12.md` | text | 719 | 9 | `013ed64c46f9bd3b90fd9dbd51cab8029c38d7b7c9d9c01a2d20764f2791dded` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.13.md` | text | 1931 | 21 | `f34e342ad0cdd6f36a099ab88dc185d4a1a9ac04118bc518161b537f996d38e9` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.14.md` | text | 2842 | 22 | `a2f87b5fa46bf307d2408349baf1d5b1b49478fb69eea0df813be27a2d7daed1` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.15.md` | text | 3977 | 43 | `b2212e9490747b87b23f7a579bc6e3364d530b7717ef8b6090b3ecf53da7f6ea` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.16.md` | text | 3705 | 33 | `13045ec0cab9e361c79eaa53a469ce22509671d89ac61a2226526cf17ba82e0c` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.17.md` | text | 1359 | 24 | `96c73a3287427fcd35c8bc3ba91c2beb9b59fd3a2c02a37952a23d3f56b59772` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/winit-0.30.13/src/changelog/v0.18.md` | text | 4418 | 53 | `cfdc563b8c31ea84a76689d8845e1d85b382bd21155699a6f671db5b835831b1` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.19.md` | text | 2157 | 28 | `57f7858a988dd1fa0f2aebe19cf95784cc4b1747f495e9e5d4e841d1c59b1859` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.20.md` | text | 14179 | 201 | `4ddc2585c4ada036c3e06ae4dff1fb57e75d76eb8a984923f3d3608ff0a354d8` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.21.md` | text | 1362 | 17 | `ffc25b8ae4c40ab48df8513366943320a8bd58e6b6daf86406bda207b53c5611` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.22.md` | text | 2083 | 38 | `8e57dfb6aafab6ef7ddc939005d2e67ed6d3fbae7858f51082646ad580c7720e` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.23.md` | text | 5202 | 66 | `91471ee98508dd868feabc3dcc2950c5f4d8b5da5095ba53edb1396a9dc4efeb` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.24.md` | text | 1998 | 29 | `c3bfe54e9304f00676bcf54dddd2afabbcae3a4875973c2905f7a0870ad3b74d` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.25.md` | text | 2728 | 32 | `2d36d794f8c11269418401f4d757f4dea38b3cbefb7d6bcc2d789a3ab27cd859` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.26.md` | text | 2781 | 37 | `05514c251a9763955f8d5f4c268b4bc616f992168249cab8d46556b523df5f58` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.27.md` | text | 9008 | 108 | `bf7aa97189da53508162cf68d61b0b33b5bd2bfb131dc81629908397a3dd2ef5` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.28.md` | text | 7232 | 101 | `da5272d99e31daa3cdf4ad871b78346b01cb06ea101f963d42e6a787a868a553` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.29.md` | text | 18911 | 290 | `71751cbece0d34c5967cc9a3f2f903217616515f47edb066d4513c8414a81078` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.30.md` | text | 17390 | 414 | `f2fd9f4273e61b517cdc0d827b95f672cb8fc082658e587fc845b0b0a027613b` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/winit-0.30.13/src/changelog/v0.8.md` | text | 1497 | 34 | `fdb491cd55aab83a5934d1ec8f384abe573acc555d3a9b967a2ba53f29d16ef6` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/changelog/v0.9.md` | text | 1391 | 23 | `0964e8d97ac73af41259d0ff9fc13448a3849921ec1258e8a0333060217c3190` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/cursor.rs` | text | 8380 | 264 | `33adc3370d4676019a1a07f2a118f0eb895a3d328d9dfa8297ff93565217651c` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/error.rs` | text | 3806 | 132 | `f5fcd237df6da6f4f5e78df564b01dfc3ff100cef4a9fe6b60572d374f15209f` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/winit-0.30.13/src/event_loop.rs` | text | 24923 | 652 | `85c4650bf0364eb10e8b3e7c6bb48d88b694e22a9e4da69e4283134aa11b951f` | third-party dependency, immutable; full scan markers: unsafe=5, TODO=1 |
| `vendor/winit-0.30.13/src/event.rs` | text | 47433 | 1184 | `16444193b372e2b3620c04fc1ca62fdf432e0c01fdfd343458fd4939cff4e6fb` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/icon.rs` | text | 4199 | 118 | `7ea5eae7b6b06fe75d2feadb2726c75444d4f763de9d73a87de30270f597f0c0` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/keyboard.rs` | text | 69402 | 1805 | `8bcf4cfa47a1ef1b91dcff491dec4745f3fa43f980f8761427aa962fd547febf` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/lib.rs` | text | 9765 | 218 | `19f9a320d902297b82e0bd2eebba95fee18aed963015678da3f64f01b1bab2e5` | third-party dependency, immutable; full scan markers: unsafe=2, TODO=1 |
| `vendor/winit-0.30.13/src/monitor.rs` | text | 5627 | 168 | `ea5570e17ba3bd86196cfe78f5e2041334f68ac954f3774e3afd90d4916aef79` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/android/keycodes.rs` | text | 28574 | 609 | `df7874c0fa9eb4a5ebb02bfe03eb514cc8ea295118f6d51a8c26d11eb1595873` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/android/mod.rs` | text | 39245 | 1142 | `d8ac61263b9419481471203c77e1dda89e3bf0d9cfbcf03fd84d4a3eac5f2621` | third-party dependency, immutable; full scan markers: TODO=7, FIXME=3 |
| `vendor/winit-0.30.13/src/platform_impl/ios/app_state.rs` | text | 35545 | 926 | `628d3227d7be08691da6028b9377b2a672f04bd0eb26e55f8f5579fd75ded733` | third-party dependency, immutable; full scan markers: unsafe=11, TODO=1 |
| `vendor/winit-0.30.13/src/platform_impl/ios/event_loop.rs` | text | 18898 | 495 | `3f63f13e9225c96d9ab40a4e96b36afab3b62c9e7c7c1addcc5430355c80d3b4` | third-party dependency, immutable; full scan markers: unsafe=24 |
| `vendor/winit-0.30.13/src/platform_impl/ios/mod.rs` | text | 1545 | 53 | `54ac4a3c24781e03ae4f05c3048a8dbcb83b12eefd5fda3fd56db121a371ddf3` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/ios/monitor.rs` | text | 9636 | 278 | `1c9d5da9148103fe295b446d9d60fc109273fe85873d61063ecd918cee81d2c3` | third-party dependency, immutable; full scan markers: unsafe=7, TODO=1, FIXME=1 |
| `vendor/winit-0.30.13/src/platform_impl/ios/notification_center.rs` | text | 913 | 28 | `5d751ad6b894f47126c2f3803ee4dff17b020cb2ae9f5f1e3d5c11b6e90afdee` | third-party dependency, immutable; full scan markers: unsafe=2 |
| `vendor/winit-0.30.13/src/platform_impl/ios/view_controller.rs` | text | 6904 | 177 | `9ced516da0928f4bf8dbc7751be734a9248a1acb385fb381242e9bf426fe9acc` | third-party dependency, immutable; full scan markers: unsafe=3 |
| `vendor/winit-0.30.13/src/platform_impl/ios/view.rs` | text | 25995 | 608 | `a802656d119b6ac7cf0f1a0522b560942bab6ada3ee50e707f4db278dbf32e92` | third-party dependency, immutable; full scan markers: unsafe=15 |
| `vendor/winit-0.30.13/src/platform_impl/ios/window.rs` | text | 27040 | 751 | `3e58d8573f4de6d58d07119534c07c472dc43da23237cf1fdd87022ec1f40097` | third-party dependency, immutable; full scan markers: unsafe=9, TODO=2 |
| `vendor/winit-0.30.13/src/platform_impl/linux/common/mod.rs` | text | 14 | 2 | `659274cef27ce2e61f0e448b2441e0d950e1be702fa2b38f95acb31c3b95e7fd` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/common/xkb/compose.rs` | text | 3547 | 124 | `7479c4efe9b692fad8d7150ed088f4407185b20f8a29c2ed1fd865cc075d7864` | third-party dependency, immutable; full scan markers: unsafe=8 |
| `vendor/winit-0.30.13/src/platform_impl/linux/common/xkb/keymap.rs` | text | 41267 | 1045 | `3ebd4f4152479b472b5c2efbb7db8f29ec520f770547943afe4fbb75a4c9b550` | third-party dependency, immutable; full scan markers: unsafe=7 |
| `vendor/winit-0.30.13/src/platform_impl/linux/common/xkb/mod.rs` | text | 14691 | 417 | `519407009fe04fbeac1151419f0b77d6b8a47b743cd27639e8a878db1176abab` | third-party dependency, immutable; full scan markers: unsafe=7, TODO=1 |
| `vendor/winit-0.30.13/src/platform_impl/linux/common/xkb/state.rs` | text | 6114 | 190 | `92c3d3c081d97414895706323f97ee6d98be3db377e2875f4935e742050279d9` | third-party dependency, immutable; full scan markers: unsafe=11 |
| `vendor/winit-0.30.13/src/platform_impl/linux/mod.rs` | text | 33746 | 1045 | `c9b9fe5a5cabb9ab2d46cd219d42c78c25755199c775075f7c6bf828874974d8` | third-party dependency, immutable; full scan markers: unsafe=6 |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/event_loop/mod.rs` | text | 31078 | 811 | `665bdf55d0ea09c32cd76296a7acd5e0e4636490e76d1935af4b73aec87e7eb7` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/event_loop/proxy.rs` | text | 819 | 29 | `dc81c6945dfc748da1ce7145b544885372f3e617f7322d456545ac15f49fe8d2` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/event_loop/sink.rs` | text | 1579 | 54 | `e87444226d930967bb5df955530c46b72c7dccd3cf089e51db68616ecbd89a8a` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/mod.rs` | text | 2460 | 86 | `7e2be6e0bfee8607278033fc7e3bdbf264b44aadbc1e2463856bc4e7e224ad5e` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/output.rs` | text | 4821 | 164 | `0c2f6e88da04832580cda0275f6a58278577d8a2ea09e5cd95ea3a9aa91d2f19` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/seat/keyboard/mod.rs` | text | 14815 | 381 | `cf935a2c7202c7f63973cffb52f0dad59e2c45751b9327c36ba6aafb644353e4` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/seat/mod.rs` | text | 8023 | 236 | `4b9c0375ab831b5215217cfa8d72b04843274575ec090b99b044b56216b160ba` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/seat/pointer/mod.rs` | text | 18190 | 503 | `f7f6fa2cf6bc0dbc0fcb85a663265f78a12f79a6e2853590bf08b0924c5c2f0e` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/seat/pointer/relative_pointer.rs` | text | 2830 | 84 | `5bc3c5ee11549847c3e247a0123be0fe02b67125164532af4d239961d7ffb011` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/seat/text_input/mod.rs` | text | 7412 | 202 | `66a1031729036bce8bea674c20861f7b8db90dc47b9b34010bf9d59bebd876f1` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/seat/touch/mod.rs` | text | 6855 | 221 | `53373a615af13c7da82eb94e18f22a35a7a59ef1ce86d5093de93be9c2458fc2` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/state.rs` | text | 15235 | 436 | `213c7dcfe6ff5c9cdf2b23eb01ed82b56699675737ef74fda3ea111a89e3e32b` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/types/cursor.rs` | text | 1699 | 60 | `7eeca0a7d0b94fc2151146d172f20655cd32fd23fbb002b1401516341005a606` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/types/kwin_blur.rs` | text | 2136 | 69 | `9e5ba8fc1df2510cfc7aca45c5fe874dfe9f2205c576e9d6572e661ecf0fd9fd` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/types/mod.rs` | text | 170 | 8 | `03b4e25ebe6c99d9a1978481e8b777dba13fe6af56ec62d53d4ed29c8e0441a9` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/types/wp_fractional_scaling.rs` | text | 2689 | 79 | `3dfb18911499a4c2db30c7226a5c0f2e1b8b741900762128f1499f6241309fde` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/types/wp_viewporter.rs` | text | 1996 | 66 | `0fe455f59d7704a148605a91aaf7ddbbae4f6b896492b762f4deb219831f95f7` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/types/xdg_activation.rs` | text | 3609 | 104 | `85753f3addc822132606021fc66667091e8f64095a4720675609fb029dd7c880` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/window/mod.rs` | text | 26215 | 764 | `33a184223f80b81dc2d158c33c839ae47cf828af5d20cadabb84c650e13dccbf` | third-party dependency, immutable; full scan markers: TODO=2 |
| `vendor/winit-0.30.13/src/platform_impl/linux/wayland/window/state.rs` | text | 44739 | 1221 | `c4f99c47a5639bffc09fda96822781327520135f4fed45e6026ca7767c1ab03f` | third-party dependency, immutable; full scan markers: TODO=3, FIXME=1 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/activation.rs` | text | 6444 | 195 | `f353761b173c11c6e1301bdb6ad8f5155d605b4fe499188aa4bea6752154d6d6` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/atoms.rs` | text | 2816 | 118 | `f9082ccd55dd056d52857e05051fcb4678d14e3713193877eff92c5002a2ae6a` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/dnd.rs` | text | 5686 | 175 | `72e1feb8fab558cb03706eb7ff2421072870bd607caa7145824159048dc8c021` | third-party dependency, immutable; full scan markers: unsafe=5 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/event_processor.rs` | text | 75328 | 1884 | `7ea8652a94f4a20088fe415fe06a034b1b2ff2103d2c0c8c67a9ab1a08f01209` | third-party dependency, immutable; full scan markers: unsafe=34, TODO=1 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/ffi.rs` | text | 149 | 6 | `84e6f304784ad423f592e1a8e61c609cd5ece242c9083de6f30050a281acbdc4` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/ime/callbacks.rs` | text | 7390 | 207 | `9b77652d09f11a0286eb928e03a769999e805acfde3c68e43a4f1d2db9d75dc1` | third-party dependency, immutable; full scan markers: unsafe=30 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/ime/context.rs` | text | 12857 | 377 | `8bdc878536f6d24a60de27a94d5a222481004c5d04ae1102f030ae74fa347a19` | third-party dependency, immutable; full scan markers: unsafe=27 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/ime/inner.rs` | text | 2435 | 75 | `6d2769d6fe81e7adfa47e8fe6c6c99ac0d2355866fa43b595446d4616ad3db58` | third-party dependency, immutable; full scan markers: unsafe=11 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/ime/input_method.rs` | text | 12443 | 346 | `2778133a47ec51e95c044e541fe374a591a64543e8d3a6ab1792638725dddb33` | third-party dependency, immutable; full scan markers: unsafe=13 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/ime/mod.rs` | text | 7484 | 234 | `967074f9bcf7eb8e8bbffce02637b9b457b233abc2f35ea99c41fa151060d31e` | third-party dependency, immutable; full scan markers: unsafe=6 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/mod.rs` | text | 35849 | 1065 | `de5ce27adfe22e4682d26fab430b00bab02e1f158c104e2c05c175bf419cae0f` | third-party dependency, immutable; full scan markers: unsafe=13 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/monitor.rs` | text | 11127 | 356 | `d85ba1e7d53155b00e1bca9e24e167eda5e504f4871b73be9f439983b4744ab3` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/tests/xsettings.dat` | text | 6841 | 2 | `2a4ee636742deb919cd927b930cd4bc96c6cd3e826c75f1813fe9660bf55f949` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/util/client_msg.rs` | text | 998 | 32 | `3e7ba1d37b8608c8f89a33bcd84d06c8d90702d46839d66432ce9e220f3fcb8c` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/util/cookie.rs` | text | 1571 | 56 | `fe30dafcd579c7da3b471efe0699a9ded4f30afb1b20a8eafb4617a4d6b485a7` | third-party dependency, immutable; full scan markers: unsafe=4 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/util/cursor.rs` | text | 5236 | 175 | `9829c1a8d79df8e50d201503113b556416848aaf57bd9972e5bda8dac20a05d2` | third-party dependency, immutable; full scan markers: unsafe=5 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/util/geometry.rs` | text | 10720 | 266 | `434458b2005f6491d01b8ffad82cbf081f7f13baa5f8efdc6577abd34c0e7e98` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/util/hint.rs` | text | 5055 | 170 | `9368aa3edccb2b94f812f326e3f1de468db0aca76a278a333d28699e15e8fc15` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/util/icon.rs` | text | 1195 | 37 | `fd331e5e739ec4cfe1887e923fc373d6eb68f4e64345f661478fa72cc5e7b9a6` | third-party dependency, immutable; full scan markers: unsafe=2 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/util/input.rs` | text | 3573 | 107 | `cf6acdfe4f50685f274b27247f0bbfd891e41b3358e8292c45a9bed9211d6868` | third-party dependency, immutable; full scan markers: unsafe=5 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/util/keys.rs` | text | 1711 | 76 | `8896e8bd8f131b5002032f3add8dce81a9d1a715dc7d69d52632623f0a5ab08e` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/util/memory.rs` | text | 949 | 43 | `0ae608947f78b8f216a173845dcff4999b679512511a63dc60e026ddc036c2ea` | third-party dependency, immutable; full scan markers: unsafe=3 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/util/mod.rs` | text | 2387 | 78 | `8e45d69125bef7e5f41197c3a6cd935899c09d59e2c2cfabcd43cf54664bf3d5` | third-party dependency, immutable; full scan markers: unsafe=2 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/util/modifiers.rs` | text | 5750 | 188 | `590382a2a75f54def7f37cdae0fb55877bf42954d1aca5748408b707113bda79` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/util/mouse.rs` | text | 1113 | 50 | `8996b9153f9922b378dc56b2097a99a5d43c5eb5c79400bb64b8e3e3e0299b80` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/util/randr.rs` | text | 6624 | 187 | `df78fe84134258910baea6d6b937e6fc4fa5cc64b1a6bccb868c4ccd644e9f16` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/util/window_property.rs` | text | 6142 | 197 | `274ff44dc3d625ba351770660ed28381388832ce62ceb2dbd70881edf56bf8ce` | third-party dependency, immutable; full scan markers: unsafe=1, TODO=1 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/util/wm.rs` | text | 5363 | 138 | `7cb2c5813fb502babcaca9ae5c2806587f17e7d8c3ecfca81eff1e89cb547ae5` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/util/xmodmap.rs` | text | 1665 | 57 | `9d1715ea0b195dc4fb75d5366410e49130eb942e7906f48b5728e0b79e3f678d` | third-party dependency, immutable; full scan markers: unsafe=2 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/window.rs` | text | 76408 | 1939 | `a16ffe52b403b3285066a8962b5238524923d82a47d0f89716b9db853825e196` | third-party dependency, immutable; full scan markers: unsafe=3, TODO=2, FIXME=1 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/xdisplay.rs` | text | 11491 | 357 | `a56b32e3768c3a5fc4cc34e4d3d889cb7cd9489f242fe2b9cddd22ee7da4149d` | third-party dependency, immutable; full scan markers: unsafe=10, TODO=3 |
| `vendor/winit-0.30.13/src/platform_impl/linux/x11/xsettings.rs` | text | 9339 | 326 | `5032550b474a82cc9116d570da10e1e0bfdf7d4427513c6de4151570ba193ff5` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/macos/app_state.rs` | text | 18327 | 447 | `5b6a46603937d8d8afe6863423c0970e035036afdf22abaf94eccc1392d1d67a` | third-party dependency, immutable; full scan markers: unsafe=7, TODO=2 |
| `vendor/winit-0.30.13/src/platform_impl/macos/app.rs` | text | 7851 | 196 | `f74757c7f256e171dee102f061f9d59efdf41e669d3712fb075e5964a75d55b5` | third-party dependency, immutable; full scan markers: unsafe=17, FIXME=3 |
| `vendor/winit-0.30.13/src/platform_impl/macos/cursor.rs` | text | 9033 | 226 | `afc12fc75a5eba8041641cf36a72f21dc62bad5d51a9ef4c0c3d52ccc29c8de7` | third-party dependency, immutable; full scan markers: unsafe=15, TODO=3 |
| `vendor/winit-0.30.13/src/platform_impl/macos/event_handler.rs` | text | 5442 | 140 | `0bc1502a9404e98a4c93853966eca0a23e8e99565676e241a2de32c3da02a1d9` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/winit-0.30.13/src/platform_impl/macos/event_loop.rs` | text | 18904 | 524 | `f83bceb5fc100cbb219bc181d431f830f26b54710dd49a38535bbeff61a108f1` | third-party dependency, immutable; full scan markers: unsafe=8 |
| `vendor/winit-0.30.13/src/platform_impl/macos/event.rs` | text | 24248 | 617 | `3ed85cc748db1597c85720bf92fb0f0ba946e57700992450ca6bb77563bd2bbe` | third-party dependency, immutable; full scan markers: unsafe=12, TODO=1 |
| `vendor/winit-0.30.13/src/platform_impl/macos/ffi.rs` | text | 9370 | 257 | `3922366de3037bf6755059759877bc98caf225ae32a98a1b7a61f75ad7711e96` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/winit-0.30.13/src/platform_impl/macos/menu.rs` | text | 3533 | 108 | `27168acf180a882e267f786a0e0af55273eedc3b83036a2075692929495f752a` | third-party dependency, immutable; full scan markers: unsafe=2 |
| `vendor/winit-0.30.13/src/platform_impl/macos/mod.rs` | text | 1716 | 62 | `1e00c9712ec31867975125e3ced8100b70617e01fe7f955ae6802912c14c9ca5` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/macos/monitor.rs` | text | 15099 | 410 | `e3d94c3f6ef1e0f917df54e048ec8215d967d633c9df1645f7e8a3e9ec2d302c` | third-party dependency, immutable; full scan markers: unsafe=14, TODO=1, FIXME=1 |
| `vendor/winit-0.30.13/src/platform_impl/macos/observer.rs` | text | 12515 | 313 | `d006ecc24d9d69aa1a4d2f72aa2f86e57233977537d454d1c199e41d4ac95f44` | third-party dependency, immutable; full scan markers: unsafe=17, TODO=1 |
| `vendor/winit-0.30.13/src/platform_impl/macos/util.rs` | text | 706 | 28 | `73a2d714ec8f43a978faf5b4145398bdac4f5b99a129c211201305cd30daa840` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/macos/view.rs` | text | 46413 | 1143 | `49a81981c087d9ac27fd0c421b44e0e48164020f6a3d7d0a328af311347a192d` | third-party dependency, immutable; full scan markers: unsafe=39, TODO=4 |
| `vendor/winit-0.30.13/src/platform_impl/macos/window_delegate.rs` | text | 78074 | 1911 | `96f858f62f4d0835671074115839305ee4e854b2a2542b3c4c22649f4e7edeee` | third-party dependency, immutable; full scan markers: unsafe=51, TODO=2 |
| `vendor/winit-0.30.13/src/platform_impl/macos/window.rs` | text | 3669 | 127 | `db050fcc70231ddd69d1b0b9f0d561ccccd03e1d72acd24ecb6794c19a4635ed` | third-party dependency, immutable; full scan markers: unsafe=2 |
| `vendor/winit-0.30.13/src/platform_impl/mod.rs` | text | 2233 | 79 | `fa35cab50bc99c742a5ec7f4c4a66b6e4a05b02cf07496e0b62eca0992c687a3` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/orbital/event_loop.rs` | text | 34221 | 830 | `18c45007f13fcb95229b36bfa271f554be79222f83a620372f2122222580a8b3` | third-party dependency, immutable; full scan markers: unsafe=1, TODO=3 |
| `vendor/winit-0.30.13/src/platform_impl/orbital/mod.rs` | text | 6853 | 256 | `af76bbd7ce377ba9785dcb4abc494622ebf8d103b09857ce002de78c164db91d` | third-party dependency, immutable; full scan markers: TODO=2, FIXME=2 |
| `vendor/winit-0.30.13/src/platform_impl/orbital/window.rs` | text | 15840 | 510 | `f6103ac0c044917a4a3d9a31fbb50ece3f325612e0d3018ae57419bcf310a4ae` | third-party dependency, immutable; full scan markers: TODO=7 |
| `vendor/winit-0.30.13/src/platform_impl/web/async/abortable.rs` | text | 2196 | 97 | `5e61da59a1991586efdd66b74b490eb112b7cca4b3b48877af0526568755abab` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/async/atomic_waker.rs` | text | 881 | 36 | `a944280443a09012b9db62ffed863d814fbd1692a2cebdfdcb322b3ec8d16000` | third-party dependency, immutable; full scan markers: unsafe=2 |
| `vendor/winit-0.30.13/src/platform_impl/web/async/channel.rs` | text | 3313 | 114 | `03eb0f7a3da7e215595b5a3757399b3aff21793823a6c1be6396fc99167f94bb` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/async/concurrent_queue.rs` | text | 1250 | 53 | `bfa89b616a3f2ae7f70e8c465313a3ed38145cc6735f19a67c24b8d6d3148ec6` | third-party dependency, immutable; full scan markers: unsafe=2 |
| `vendor/winit-0.30.13/src/platform_impl/web/async/dispatcher.rs` | text | 3934 | 107 | `506df16036a6eb29d77f5fa29f13d48d6de02d15b231befb109d5955ac23d9a8` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/winit-0.30.13/src/platform_impl/web/async/mod.rs` | text | 599 | 20 | `06ea2b1d5c47a895e724b8135cc724a240d0a6403cd323df3b486cae79450b12` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/async/notifier.rs` | text | 2043 | 73 | `17011791c6559b42e15d094fa45db51529964b7ec996dd7d34112bd4e256461f` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/async/waker.rs` | text | 3915 | 132 | `b5ef9ac5f0bc3d12adab26e6081b3bd313966d0260e9d1fb2a5bb4b269684529` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/async/wrapper.rs` | text | 2931 | 90 | `eb41264db9aa3147d7e54009bdc1b425f1b24c00b8f64637fe51df6aaffd4105` | third-party dependency, immutable; full scan markers: unsafe=2 |
| `vendor/winit-0.30.13/src/platform_impl/web/cursor.rs` | text | 25160 | 731 | `023aed1f07580c6899166f5d88256b768e8b59d4d984baf2f08e37ec030ced98` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/device.rs` | text | 182 | 9 | `9eaf3bd82fd9ed457820a67f7512e212e1a268b39848c1accdb5ffc84ad534a8` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/error.rs` | text | 210 | 11 | `c6d0dd1359e13323519dbe03d897287bb7c45288392ea024fddd0a85b464c166` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/event_loop/mod.rs` | text | 4322 | 120 | `ac74ce0ad630178e3a713a09ef792fa8df6832afc71caa202dc258a94fca8b1a` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/winit-0.30.13/src/platform_impl/web/event_loop/proxy.rs` | text | 839 | 30 | `ce518449ee58779dd8c5ae56b02f93f75449d79574cb823e41cede16e242bb5f` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/event_loop/runner.rs` | text | 32391 | 809 | `997d99464b34872c573bd6d6bb14ac6cc78714726ab2a63bb69cf50069907fb4` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/event_loop/state.rs` | text | 361 | 19 | `f6ded40cbad192a6e56b0baecb99f185eed83c8fe2c92d0fbd4e4f366f983b3a` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/event_loop/window_target.rs` | text | 27002 | 686 | `d557cdd8b0848cf5856678bab3e4d1dd7fb0de5944d2a16da43890faa9a5032d` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/keyboard.rs` | text | 24550 | 523 | `1833122b52af11f35cc814435e41f97e6d446ded93034043403821e5f923ca46` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/main_thread.rs` | text | 2691 | 97 | `74a72296423b499a1a0a4b51e70a204bf342049a69314b3e5116b43f9e6e91a3` | third-party dependency, immutable; full scan markers: unsafe=4 |
| `vendor/winit-0.30.13/src/platform_impl/web/mod.rs` | text | 2280 | 51 | `5c62437ec3cd4b5ae239fc5753dbf0d6c0a7d9f9217506dc9a4beaa0b6b18f27` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/winit-0.30.13/src/platform_impl/web/monitor.rs` | text | 1126 | 54 | `59c5f8c9e7ee04a011a9fd46d138b4caaf1493b1d522c9a166989714e08b3168` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/web_sys/animation_frame.rs` | text | 1700 | 61 | `7e43879d376d3a816be01c3ce9b767159847b25eec502dfb1eed84828a0bcfc9` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/web_sys/canvas.rs` | text | 19943 | 566 | `b7d4660d9c5595b3f97edf7396db46f5a6d03641a65bee210bd8e479dbf32b0e` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/web_sys/event_handle.rs` | text | 1175 | 39 | `59cc71b2ad1983fb860338ea96d2d55aced834221d7b060d5fff5afcaebb9cfb` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/web_sys/event.rs` | text | 9116 | 271 | `3811c5b2554004989627d13e88c4bcb59a636b1313f0e243712b35e12053f5d2` | third-party dependency, immutable; full scan markers: TODO=2 |
| `vendor/winit-0.30.13/src/platform_impl/web/web_sys/fullscreen.rs` | text | 3238 | 104 | `3c1cbfba76bf0c9df9963bdecea8b1eddcf7d53abdb3883ee7d261dafb7f52ed` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/web_sys/intersection_handle.rs` | text | 1035 | 34 | `82a8bb4f917e733f90469976c0b843f82e0080b22f85e43b8c24b5e25754d3cc` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/web_sys/media_query_handle.rs` | text | 1521 | 49 | `4e7ef23f920b86ed7ff0c14fe55e4b383c9638701ebd256a3e375fb476771707` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/winit-0.30.13/src/platform_impl/web/web_sys/mod.rs` | text | 7554 | 234 | `8006422e31e6428f3e3e8aaf9eb1a462af316d830b63265c0517d8718e1d0177` | third-party dependency, immutable; full scan markers: TODO=2 |
| `vendor/winit-0.30.13/src/platform_impl/web/web_sys/pointer.rs` | text | 9849 | 245 | `519d06145c1f600b3baf6719bb2c0b3a1ad429ea14e2f4a92890902dff2ff358` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/web_sys/resize_scaling.rs` | text | 10514 | 303 | `f859ff196a3c5baa5aae520dbc3c29b7652466d739c1c46a906b6c81dbd06580` | third-party dependency, immutable; full scan markers: TODO=3 |
| `vendor/winit-0.30.13/src/platform_impl/web/web_sys/schedule.rs` | text | 11398 | 343 | `07238d61b8f6d5636fecb76c68e91c8114c51a67ee66ae733ed28516d0aef933` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/winit-0.30.13/src/platform_impl/web/web_sys/worker.js` | text | 254 | 11 | `985d998f8d21cd9816a07cdbfa374001db8b61bc71c2cc274bff84903ea52cff` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/web_sys/worker.min.js` | text | 128 | 2 | `7420fea046a13a152cdacc189c2003fa20c67fe5ef2bdbec2769f68ca75c57f5` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/web/window.rs` | text | 14287 | 478 | `e0efb601acc2e137a82ba3c1d100df2bf212d1e3ee0abd1057164cc795c9b4be` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/windows/dark_mode.rs` | text | 5891 | 171 | `f1b5be3dd16e56ed99b706560708ab201b680b523c7fe9727bf4a58caf61a317` | third-party dependency, immutable; full scan markers: unsafe=9 |
| `vendor/winit-0.30.13/src/platform_impl/windows/definitions.rs` | text | 4642 | 149 | `0e19bcae4fc32e53951aaaf2d3b8d2aa5426c5ba136b465f2d2ac5959d6f0c1c` | third-party dependency, immutable; full scan markers: unsafe=22 |
| `vendor/winit-0.30.13/src/platform_impl/windows/dpi.rs` | text | 4468 | 113 | `f3d9b32cb746e3ff22667432c91d9a7c1f621fc1cfd747388618b4cb9bce4aad` | third-party dependency, immutable; full scan markers: unsafe=11 |
| `vendor/winit-0.30.13/src/platform_impl/windows/drop_handler.rs` | text | 8598 | 238 | `353e0edf16139487a51c7dd9ce3f25fa3474b2dbc7eeb27c11b68d2f3dcc2fb5` | third-party dependency, immutable; full scan markers: unsafe=30 |
| `vendor/winit-0.30.13/src/platform_impl/windows/event_loop.rs` | text | 112874 | 2684 | `21549920b71ecf9514773e45766b2e8f59d179243cef24361730cfeb125f8a0d` | third-party dependency, immutable; full scan markers: unsafe=127, TODO=1, FIXME=1 |
| `vendor/winit-0.30.13/src/platform_impl/windows/event_loop/runner.rs` | text | 15285 | 407 | `8de062da2027bbba65ae5cbf683736866268749d98050b8f34a0fb75d4569d6e` | third-party dependency, immutable; full scan markers: unsafe=3 |
| `vendor/winit-0.30.13/src/platform_impl/windows/icon.rs` | text | 7768 | 266 | `459af35a9a52edc0d1bc6b2ed0eed4ba708dd129ac6b2b01f9d35664b019765f` | third-party dependency, immutable; full scan markers: unsafe=10 |
| `vendor/winit-0.30.13/src/platform_impl/windows/ime.rs` | text | 5602 | 163 | `ef44a757d44bc890c08f264e6fa7a56cd693fe0a44cb2f35f67784d0822b1711` | third-party dependency, immutable; full scan markers: unsafe=27 |
| `vendor/winit-0.30.13/src/platform_impl/windows/keyboard_layout.rs` | text | 43722 | 987 | `cb12ce42d8eee5142bf970fdc68af2b807af1e63620cf1ff93ad7ebca0bae851` | third-party dependency, immutable; full scan markers: unsafe=6, TODO=2 |
| `vendor/winit-0.30.13/src/platform_impl/windows/keyboard.rs` | text | 52914 | 1244 | `9f2e8b56c6b91d2988cbbb0e1276857527c8911987b26c80171ccce6e17b1d12` | third-party dependency, immutable; full scan markers: unsafe=7 |
| `vendor/winit-0.30.13/src/platform_impl/windows/minimal_ime.rs` | text | 2185 | 68 | `655cd53dcb941a3358e9745fa84e2671c0f13f489aaffae20816c9e91fcb07cd` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform_impl/windows/mod.rs` | text | 5404 | 197 | `3824213ab33c4e2b0188134c678d0db1cfa1fcf074def301f27e598bde01fcfa` | third-party dependency, immutable; full scan markers: unsafe=10 |
| `vendor/winit-0.30.13/src/platform_impl/windows/monitor.rs` | text | 8530 | 257 | `cca4f5a8a45100c0024e5c63970f37cf436f37f4bda11cd6a526bd987a052814` | third-party dependency, immutable; full scan markers: unsafe=11 |
| `vendor/winit-0.30.13/src/platform_impl/windows/raw_input.rs` | text | 11529 | 302 | `814e2adb01477cfa15edb05c1035494601042057929f8f7d1b9baf5a5c212f43` | third-party dependency, immutable; full scan markers: unsafe=13 |
| `vendor/winit-0.30.13/src/platform_impl/windows/util.rs` | text | 10768 | 281 | `27e2b958f2be005eca6772bff6b32c5b41276e5a5335e3004c6ea0cb62e8f8db` | third-party dependency, immutable; full scan markers: unsafe=27 |
| `vendor/winit-0.30.13/src/platform_impl/windows/window_state.rs` | text | 20210 | 552 | `011467df8255ab054c426973e7ee22c2fec06f970ab3e2c9e3c6a5d5885a62f8` | third-party dependency, immutable; full scan markers: unsafe=9 |
| `vendor/winit-0.30.13/src/platform_impl/windows/window.rs` | text | 60023 | 1576 | `33347afd176151f5b92e3a0f354776a97e8218a1a9bfb61d605e39c26b6b9a33` | third-party dependency, immutable; full scan markers: unsafe=95, TODO=3 |
| `vendor/winit-0.30.13/src/platform/android.rs` | text | 8338 | 189 | `2709e2e0733720a24dbad57de0324665d53bcaf7964667319ec360521dd74c5b` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform/ios.rs` | text | 17723 | 436 | `70f6f46b1c53dcf6985b8321f5bacb573de5c64c6c5c6a719e2658e709b0bba8` | third-party dependency, immutable; full scan markers: unsafe=1 |
| `vendor/winit-0.30.13/src/platform/macos.rs` | text | 19440 | 532 | `6e7b69df075516fc5d9c1017e1eee83633d5c426dd0282d3b694df3ebb468e09` | third-party dependency, immutable; full scan markers: unsafe=5 |
| `vendor/winit-0.30.13/src/platform/mod.rs` | text | 1271 | 56 | `90c5869f3d261a60cc33676167789888a14036caba2fd4d2226a7278548cc63c` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform/modifier_supplement.rs` | text | 1347 | 36 | `0eb5d8590f2fa83b83a9854d2ad31bef066bd0bb26229e6357450bea03bb60ca` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform/orbital.rs` | text | 207 | 7 | `ba0509ee86ce8f53f4f9da6b5b2d9536e905be51e20b0866a637b83777928509` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform/pump_events.rs` | text | 6415 | 144 | `a00c38ceb0fc1745a3640cc4ac37744adf4a204f25c469727bcc6c80e73143ea` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform/run_on_demand.rs` | text | 4787 | 112 | `d4dd96cc57583442ef2c57e3ef4bd5da60fce3d15d720f841c0bd1fb30f89941` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform/scancode.rs` | text | 1870 | 51 | `7a93e0056257173e27f9f83a010c1b70a81abb9c94c4b62e872245cfaf508708` | third-party dependency, immutable; full scan markers: TODO=1 |
| `vendor/winit-0.30.13/src/platform/startup_notify.rs` | text | 3772 | 100 | `a5d3f6a1fec13e91344f2e77b1bc43a41bbf42566c7e6ffba95bfe93fcbc12cc` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform/wayland.rs` | text | 4399 | 132 | `2594c59b1f49745d1948f3a655d9b10190b4c38feafc34e47a542567572b9988` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform/web.rs` | text | 17143 | 466 | `ce27a98c812214d048b3f046f7743793510cc1c0219b80b03bf6cd70785203ca` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/platform/windows.rs` | text | 28555 | 768 | `3a947d1fed416358699f2e63161864d200f815f66701f04e774ee600e31c7c88` | third-party dependency, immutable; full scan markers: unsafe=8 |
| `vendor/winit-0.30.13/src/platform/x11.rs` | text | 9612 | 255 | `67fdb017d26c114555457e3097a8910cb1f0b34fc12df7666011cf8c5ff0395c` | third-party dependency, immutable; full scan markers: unsafe=2 |
| `vendor/winit-0.30.13/src/utils.rs` | text | 651 | 29 | `4958dc2500974f1dbebc0b55d4c8942cd72e9302b0f698e47b306c56afbbed30` | third-party dependency, immutable |
| `vendor/winit-0.30.13/src/window.rs` | text | 73786 | 1877 | `56899803380bb9bc7d2159118b9fa2063021d61544324fa779c43f2c9e3cf1fe` | third-party dependency, immutable; full scan markers: unsafe=11 |
| `vendor/winit-0.30.13/tests/send_objects.rs` | text | 917 | 37 | `cc0769e2c25863e374d8442c02c997a9acdaa0223dfddde35adac9f8645454bd` | third-party dependency, immutable |
| `vendor/winit-0.30.13/tests/serde_objects.rs` | text | 1124 | 39 | `29ecf6cb8a5b8970353dc5d4c03b3b78977fb9b33b08702b8e01649f216614e3` | third-party dependency, immutable |
| `vendor/winit-0.30.13/tests/sync_object.rs` | text | 680 | 29 | `1075cc9772c79d5dc3953a06d06e36616e2ad57db63eae78077d4194c3f79878` | third-party dependency, immutable |
| `vendor/ww2ogg-0.1.0/Cargo.toml` | text | 1221 | 51 | `178993a81fc361620d4ea1f03e90db0fce33524dbd050567ec6daedc73ad6dbe` | third-party dependency, immutable |
| `vendor/ww2ogg-0.1.0/LICENSE` | text | 1590 | 32 | `60cea81688baaae595164aaca9ac37c56843870257de8dcb37e47eb8bad9f1e1` | third-party dependency, immutable |
| `vendor/ww2ogg-0.1.0/README.md` | text | 4296 | 157 | `72b12b4b49c7ee28fae4fb3392b080c30c3d4dd7c40bde0e0e4bd8489b77f5a4` | third-party dependency, immutable |
| `vendor/ww2ogg-0.1.0/src/bit_ogg_stream.rs` | text | 11693 | 360 | `104b7dda6e37b77c9b0e7e37ebe6c1137140cb45a4b58a449b4d34a90ddc23a1` | third-party dependency, immutable |
| `vendor/ww2ogg-0.1.0/src/bit_reader.rs` | text | 8038 | 288 | `69e10a13174c85239b86c9089ab607659082bc00ca5502ad2f82b7728552e2eb` | third-party dependency, immutable |
| `vendor/ww2ogg-0.1.0/src/codebook.rs` | text | 19279 | 562 | `3eb1d28d18b99816ee45980b2ea71ad7fdc568e6b224e26d880c313139bb14a3` | third-party dependency, immutable |
| `vendor/ww2ogg-0.1.0/src/codebooks/packed_codebooks_aoTuV_603.bin` | binary | 74387 | — | `00a93eab267d281401b1efd54e888a2e183299b9e6c446c48d09f701a89d9d27` | third-party dependency, immutable; header=91-00-58-53 |
| `vendor/ww2ogg-0.1.0/src/codebooks/packed_codebooks.bin` | binary | 74164 | — | `442e9442aad0bbd263df4d721d6747a74d440c899978b1fab984bcbf455fd592` | third-party dependency, immutable; header=92-07-A0-10 |
| `vendor/ww2ogg-0.1.0/src/error.rs` | text | 5323 | 175 | `2700a3161b2025e0f2d428ff942a07ba10cfe39dfad5607eac8953c44f345390` | third-party dependency, immutable |
| `vendor/ww2ogg-0.1.0/src/lib.rs` | text | 3530 | 111 | `dba1207de4b487849006fe18db28a71fbd4a6e50527319fa1ec9cc7d680a3c7e` | third-party dependency, immutable |
| `vendor/ww2ogg-0.1.0/src/ogg_crc.rs` | text | 6132 | 165 | `0cd3f5f8843bc426987eb8fa8d02036e28b0e498632d07558d25514b3e4ca21a` | third-party dependency, immutable |
| `vendor/ww2ogg-0.1.0/src/packet.rs` | text | 9352 | 287 | `6d71a05e278b83dc0cacef372210a2019896c3280feab47c3e988438970a6224` | third-party dependency, immutable |
| `vendor/ww2ogg-0.1.0/src/validator.rs` | text | 5650 | 184 | `b93fadfb4307722a52282d514db36ba8cfec7a45bcc7d795b448d6e297b77439` | third-party dependency, immutable |
| `vendor/ww2ogg-0.1.0/src/vorbis_helpers.rs` | text | 2273 | 77 | `a5f1db36b8e2f045feeafba67c1b0aea54d3edd38cbd7dbeed3456833f137b5e` | third-party dependency, immutable |
| `vendor/ww2ogg-0.1.0/src/wwise_riff_vorbis.rs` | text | 50893 | 1492 | `965e226f0f4fa233f15fac2fb31b6ff6daeff4516e1e9a43beaec5f6231577d4` | third-party dependency, immutable |

Files reviewed: 609
