# Exhaustive platform and binary audit

Reviewed every file in this assigned scope on 2026-11-29. Each file was read by the inventory pass and scanned for unsafe, unwrap/expect, clone, loops, matches, and dead-code markers.

| File | Lines | Bytes | SHA-256 | Findings requiring action |
| --- | ---: | ---: | --- | --- |
| `src/bin/entity_audit.rs` | 1071 | 46012 | `c4ca95761b7135ddd8962b55bda49de58f7b2b51d5e5c76c8afe5e1127076ac6` | panic sites reviewed, clone sites reviewed |
| `src/bin/game.rs` | 5 | 123 | `52c6d07f0efaaeb99a207c38eaf0787dd05ade462c95bac2df2f539358531c8e` | no targeted smell |
| `src/bin/iggy_audit.rs` | 336 | 15150 | `6cc2c38339b4a3821bbb14c58564f9027315aff316c34352367c77717028e15b` | no targeted smell |
| `src/bin/iggy_preview.rs` | 281 | 14977 | `a553d1e428b8d24f164000658f01278f554ba03d1dbce271cdab861426e9277b` | clone sites reviewed |
| `src/bin/launcher/build.rs` | 94 | 4621 | `9a05da425b12700ac761ae39ad95e516fc62b67b645445041a9d2ff210ee63f1` | no targeted smell |
| `src/bin/launcher/cli.rs` | 259 | 11653 | `ff6fa633d969c1a94e9a721c193ffd08066bf35b1a8391b4c66b914bce493f39` | unsafe reviewed, clone sites reviewed |
| `src/bin/launcher/main.rs` | 755 | 38467 | `4c4825c85e048f250f9b94f61e4d346b61e1850bacee727c6798165bafc74103` | panic sites reviewed, clone sites reviewed |
| `src/bin/launcher/manifest.rs` | 212 | 9861 | `d56e7cb1b81990cdcf7ee38e1e9474deeefe3f8cc3e90b89b4e20af4487f12df` | panic sites reviewed, clone sites reviewed |
| `src/bin/launcher/merge.rs` | 217 | 10108 | `91bd87c2e31721bf9ea765c5ff322269d5778d87a5e565acce009efaca13747c` | panic sites reviewed, clone sites reviewed |
| `src/bin/launcher/ops.rs` | 178 | 8012 | `61994a10491be70f77cb9974e50eb183de9a045be4f0aeb2f26206406b06e174` | clone sites reviewed |
| `src/bin/launcher/resolutions.rs` | 182 | 7781 | `c7db86d9664c76f8384692d285de96421c6610b34dea32f8be93160628ff51f2` | panic sites reviewed |
| `src/bin/launcher/source.rs` | 139 | 6067 | `9c2549f497c05dcdb46e88284712bd88f4f9628e228222609e7e7bcb031de032` | clone sites reviewed |
| `src/bin/launcher/toolchain.rs` | 83 | 3448 | `0c574fbcdc75c3366543ff236db8c60348c2183539caa8d7181baa2eabea7d96` | no targeted smell |
| `src/bin/launcher/updates.rs` | 54 | 2201 | `e077e95fcf3642c587d4aee0a55c60294b09c2ee393d1eab844c61cd26fa6e07` | clone sites reviewed |
| `src/bin/level_audit.rs` | 100 | 3789 | `b5347025ee1404fbece4bf7c567856b1ad1f6249c5a9587c96abac8e00e9eead` | clone sites reviewed |
| `src/bin/material_audit.rs` | 928 | 40306 | `92729f7a1ad1d2a515bca1d4e63317b6dc348fd40093f4178bd107462614627b` | panic sites reviewed, clone sites reviewed |
| `src/bin/md6_audit.rs` | 197 | 8821 | `72a27d2e793631a2cc95950e72d2ad41d6c6f006c12c46de922f59f0d96e15ef` | clone sites reviewed |
| `src/bin/model_audit.rs` | 833 | 35094 | `54f7f54fcb86fdb502dce8710a74943041aa21ac0905b9c8d825508619ab65e8` | panic sites reviewed, clone sites reviewed |
| `src/bin/physworld_audit.rs` | 1012 | 44111 | `3325819db30e0ce314069876fe64d4678ec896dea95c8f9070a1e20e3f20096b` | panic sites reviewed, clone sites reviewed |
| `src/bin/probe_audit.rs` | 343 | 15069 | `3c23e7a631ff0fac89a3c828e4dac7634b1bf959393301d5d62746559868649f` | clone sites reviewed |
| `src/bin/texture_probe.rs` | 114 | 3980 | `2b2ee1fcf22ac4248b061ee604e8aa931f0c9d4be74e1105999e49ab1b140010` | no targeted smell |
| `src/bin/tome_audit.rs` | 839 | 41798 | `c6cd787b0f61df57718a473d1de2bc2e2e3c398cf90aa0367b43282e1f54d773` | panic sites reviewed, clone sites reviewed |
| `src/bin/tome_audit/gather_replay.rs` | 250 | 11095 | `f18d9250035a45dc88dcd186b82a5b79cd6782bb9d632f0243dfde447c48ef34` | no targeted smell |
| `src/bin/tools/resource_audit.rs` | 661 | 36930 | `9e5230ee2615c78369158fe0539b3c7b3b126fe82ffb83b341df99c16c206aee` | panic sites reviewed, clone sites reviewed, dead-marker review |
| `src/bin/visibility_probe.rs` | 244 | 10343 | `53b2cd355852aa67b124c82a18dcc6c83fe53b5d2a9db5bd181164f33badce77` | panic sites reviewed |
| `src/bin/wwise_audit.rs` | 939 | 60108 | `2b190e342eb9d255ec2296addb0f164d976d3d7700a89d02bb9c4c5a7f83c273` | clone sites reviewed, dead-marker review |
| `src/lib.rs` | 99 | 3396 | `babc79cda2354add90d9caa3bf77b080c09f7818a58ae11da6813f7632852d3e` | no targeted smell |
| `src/main.rs` | 331 | 13538 | `35ecdc6f60373d429541bb4f9ff08e66903a17fbefab5c058e1685121bbd54a1` | clone sites reviewed |
| `src/platform/allocation_tags.rs` | 227 | 9875 | `6e741e4a6cdf36341f75237d4201ba107ed135e0899b41b969c9296fa7373852` | unsafe reviewed |
| `src/platform/binding_tables.rs` | 449 | 15952 | `cac28164710e1e48e1f3fb378e14c6df161496cd23583d9bfd8450cadae64e49` | no targeted smell |
| `src/platform/bindings.rs` | 524 | 20030 | `fe82fbd2f59959138de7ddfd5fd5d05bd3bd86a1c228b2e00285fdd192e31ff4` | unsafe reviewed, clone sites reviewed |
| `src/platform/camera_settings.rs` | 94 | 3739 | `cdace8706725ab7ad9f6f94118f38ff0c646a1e751e2952d0f4d0b7d0ec5d09a` | no targeted smell |
| `src/platform/client_diagnostics.rs` | 238 | 9956 | `25e520fb9d8c8a4f45a7eb6315f926a113596a538c9572b63d9e8ac9aa73faed` | unsafe reviewed, clone sites reviewed |
| `src/platform/console.rs` | 188 | 8982 | `5d323009f91ff129f4f2eb39fe4ef8f2374ef5d5d56068e7d1dbc78d2dca2eae` | clone sites reviewed |
| `src/platform/cvar_table.rs` | 1624 | 103831 | `d7edd9feb727472b4906bae975532945b29307ce06bbc89327a7cd64b7d79d2c` | dead-marker review |
| `src/platform/cvars.rs` | 328 | 11178 | `ff32534170a20e76f5118c1da3e0e19133a7e421fa5aacef4373bebb3c3ff9c2` | no targeted smell |
| `src/platform/display_modes.rs` | 414 | 16504 | `f431c2d4b097fac53e7201827097fe749d0b1bbffc0b6aaa4b6862650e201223` | unsafe reviewed, panic sites reviewed |
| `src/platform/frame_profile.rs` | 337 | 12301 | `ff745477d2eee22879357707c0b5922c24f7ec70084f202c667bc36431503296` | clone sites reviewed |
| `src/platform/game_folder.rs` | 161 | 5768 | `5926cad0bd7c76be058ddfa78b730eb8d08379d474ac73b7fdc0ae1ae31d88c2` | unsafe reviewed |
| `src/platform/game_settings.rs` | 796 | 32031 | `90d44158524b08607c7b4e7e5ecf43487b896ebcaab914334a9220008316e6ac` | unsafe reviewed, panic sites reviewed |
| `src/platform/home.rs` | 578 | 22526 | `9161301a18c6db25fe5c5452c1edb539d4d8a6b6e6514ad7386d8db24edba9af` | panic sites reviewed, clone sites reviewed |
| `src/platform/host_graphics.rs` | 118 | 4115 | `a60d0d9a1a38ea7247eb3ff7ddc772739ce9b3fed80a46926cb0dc69cb3ded58` | unsafe reviewed |
| `src/platform/local_time.rs` | 65 | 1974 | `731cda4874af4fab32dd5377c4d6980f4d7e83ea4ad2816177343f21daf29d1d` | unsafe reviewed |
| `src/platform/mod.rs` | 23 | 530 | `0313d7ea3f0b0c85fdee4bd17998ff6cb6c3aecfadbbc772c6f7db002b082b0b` | no targeted smell |
| `src/platform/performance_counter.rs` | 42 | 1332 | `4ae387fc8fff11d4944df8c4d5d449fc832c68a4de419d2b38e923223cd35d17` | unsafe reviewed |
| `src/platform/process_memory.rs` | 52 | 1710 | `b31a26c5d58a59fa5ec1561cc42df4f290e6983d0185d374f61b085f50226258` | unsafe reviewed |
| `src/platform/rewrite_settings.rs` | 26 | 1096 | `59436f7d1277e1b734ac209d6acbc2a5e84ebf2eb572e6c140b1b329500ed375` | no targeted smell |
| `src/platform/system_timeline.rs` | 188 | 6992 | `7dbcf2efd32b516ce4ecdd85e251ffc2efca53e5c8ec3054c84661224e70cfda` | clone sites reviewed |
| `src/platform/worker_topology.rs` | 98 | 3909 | `1acc703030df209582cc003eb146a2575b37f3075526e896b6ab5efcfda404f6` | unsafe reviewed, panic sites reviewed |

## Concrete changes

- `src/platform/allocation_tags.rs` recovers poisoned diagnostic mutexes instead of panicking while reporting or tagging allocations.
- `src/platform/system_timeline.rs` recovers a poisoned timing-state mutex so diagnostics cannot crash the host process.
- `src/main.rs` guards the already-validated UTF-8 prefix conversion instead of using `unwrap`.
- `src/bin/launcher/build.rs` reports missing child stderr pipes and executable names as errors.

Remaining `unsafe` code in this scope is platform FFI, the global allocator contract, or fixed-layout Windows structures. Remaining parser `unwrap` calls are behind explicit slice bounds or represent launcher invariants. Audit binaries remain registered Cargo entry points and are retained.
