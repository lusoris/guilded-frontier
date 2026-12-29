# One world, many ways to play

Guilded Frontier is a cross-platform, 3D high-fantasy MMORPG in development. A builder, a scout and a raider should each have a reason to remember the same stretch of road. What happens to one community should matter to the next.

**Playable now** · [Run the local Rust zone](../README.md#play-locally). Sunspire is the first test valley. Four bots and a terminal player can share a session. The world resets on shutdown. The targets below describe the intended game.

## Seven ways to play

Five years after the Deep Thrum opened the Starwright vaults, the Frontier Charter brings pioneers to the Sunreach. The first playable region we’re building is [Sunspire Frontier Valley](art/map.jpg). The Verdant Wardens, Ley Conclave and Runic Forgemasters keep a truce at Charter Landing.

| Path | How it connects to the others |
| --- | --- |
| Gatherers and crafters | Find a finite vein. Balance progress, quality and durability at the bench. Leave a permanent maker’s mark and keep gear in use through repairs. |
| Traders and auctioneers | Buy locally, hire caravan escorts and auction deeds and masterworks on the plaza stage. Waystones cannot transport freight. |
| Dungeon parties | Enter the Sunken Kiln with one to four players. Read the Kiln Sentinel’s telegraphs as rising instability changes the chambers. |
| Large groups | Rally ten to twenty players when a collapsing vein awakens a Kiln Sovereign. |
| Rival guilds | Enter scheduled five-on-five claim fights. Keep the hub safe for people who opt out. |
| Hosts and roleplayers | Bring crews together at the Hearthstone Inn. Food, music and rest clear Ley-Fatigue after an expedition. |
| Solo explorers | Trace the Starwrights’ footsteps, scout new seams and bring discoveries back to town. |

## The first twenty minutes we’re building

Arrive by ferry and meet Charter-Master Mira Thorne at the First Waystone Spire. Help Bram Ironhand catch a stray Ley-Sprite, then escort Talia Reed to the dig camp. Bring back a crystal, craft a marked tool and rest by the hearth. The Charter Board offers a choice of a first delve or another escort. You can also walk straight back into the valley.

Choose a [Valen, Sylkin, Stoneborn or Glimmerborn pioneer](art/lineages.jpg). The first three classes are Warden, Arcanist and Forgemaster. Ancestry, class and faction are separate choices.

## From the pier to the first seal

The [terminal trade](../README.md#sell-your-first-mining-deed) works from the pier. These are design targets for [the guided first session](https://github.com/lusoris/guilded-frontier/issues/5). The times are playtest checkpoints. Players can take longer or leave the route.

- **Arrival to minute 8** · Mira Thorne sends you out with a caravan. Protect the wagon on the way to the dig camp. Finish the fight and escort together, then prospect a vein and put your mark on an item.
- **Minutes 8–20** · The inn grants **Hearthfire Rested**. Save Ley-Fatigue for a depleting vein or a Kiln at Ley-Tier +1 or above. The prototype still applies fatigue on harvest.
- **Minutes 20–45** · Pick one **First Charter Seal** at the board. A Delver enters the Kiln, a Prospector surveys a seam and a Wayfarer escorts cargo. Test whether a player can find the next step without voice chat or a timer.
- **A shared market** · Hourly Auction Bells call players to the plaza. Bring quieter instances together at the hub and show the next bell when the stage is empty. Check the quiet-hour experience as well as a crowded sale.

## Delivery plan

| Work | Evidence needed to call it playable |
| --- | --- |
| First hour | Join without voice, find a first task, earn a useful item and understand its cost. Teach scarcity and cooperation gradually. |
| Native 3D client | Compare [Godot](https://godotengine.org/) and [Bevy](https://bevy.org/) on the same journey. Join a zone, move, harvest and use the cross-hotbar. Test 100 animated characters and attack cues at 60 FPS on Linux, Windows and Steam Deck. |
| Shared world | Save a character and an escrowed item, restart and recover both exactly once. Compare [SpacetimeDB and the Rust ECS stack](../infra/README.md) on the same 500-entity workload. Measure tick latency, memory and recovery. |
| Classes and combat | Play each starter class. Combine target selection with active blocks, dodges and aimed attacks. The current three starter classes exercise only part of that design. |
| Progression | Keep separate class and specialization budgets. Test four permanent milestones. Swapping one capstone changes only three or four adjacent talents while preserving existing builds. |
| Player economy | Carry a shipment between local order books. Track quality from source through crafting, repairs and sale. Test fees, localized loss, specialization limits and player-run inns against inflation and monopolies. |
| Social play | Find a party by tags, language and pace. Test a 30–60 minute solo expedition, a duo route and a demanding group encounter independently. No recurring attendance requirement for permanent progress. |
| Living world | Keep people, caravans and resources moving outside view. Check new stories against dated facts, causal links and each character’s limited knowledge. Keep the simulation authoritative. |
| Regional scale | Keep friends together within EU, NA and APAC latency regions. Stress crowded borders and test handoff, prediction and rollback. Preserve place and ability names across chat translations and captions. |
| Portable rules | Load versioned WIT components. Replay identical inputs through precompiled WASM and Pulley without requiring runtime code generation. |
| Access and platforms | Verify remapping, an adjustable camera, scalable HUD, pings and visual plus audio cues. Then test touch and one-handed layouts. Console SDKs and certification remain open. |
| Trust and operations | Audit economic flows and replay anomalies server-side. Give support read-only evidence and an independent review step. Require humans for serious disputes and sanctions. Run balance bots and accessibility checks before rollout. |

## Boundaries

The first playable build requires no generative AI service. Offline tools can propose lore and check consistency. Future translation, dialogue and support features need separate review for privacy, disclosure, cost and accuracy. A model cannot award loot or decide combat outcomes.

Players should be able to compete without buying power, progress or random rewards. Art and audio need a source record and rights review before inclusion in the game.

[Architecture index](adr/README.md) · [Local setup](../README.md#play-locally)
