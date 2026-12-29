# One world, many ways to play

Guilded Frontier is a cross-platform, 3D high-fantasy MMORPG in development. A builder, a scout and a raider should each have a reason to remember the same stretch of road. What happens to one community should matter to the next.

**Playable now** · [Run the local Rust zone](../README.md#play-locally). Sunspire is the first test valley. Four bots and a terminal player can share a session. The world resets on shutdown. The targets below describe the intended game.

## Where the roads lead

The regions below illustrate how one set of world rules can support different lives. These are working concepts, not a launch map.

- **Ironmark Bastions** · Mining towns, forts and exposed passes. Three factions fight for territory in scheduled windows. Owners must defend their own holdings. Chokepoints and area attacks give smaller groups a chance against a massed force.
- **Rootwood Archipelago** · Homes, workshops and markets along forest rivers. Overharvesting shifts wildlife toward settlements. Restoring habitats can keep a community fed. Builders place objects freely and pay for upkeep as their estates grow.
- **Ash Citadel and the Deep Ruins** · Explore a fallen civilization in a short solo or duo expedition. Take a coordinated group into a separately designed raid. Spatial puzzles, readable attacks and quiet recovery phases give each encounter a rhythm.

Personal waystones can bring people home. Bulk cargo has to travel by road. As a result, a shortage at one end of a route can create work for a smith, a caravan master and an escort at the other.

## Delivery plan

| Work | Evidence needed to call it playable |
| --- | --- |
| First hour | Join without voice, find a first task, earn a useful item and understand its cost. Teach scarcity and cooperation gradually. |
| Native 3D client | Use Bevy and wgpu on desktop. Join a zone, navigate to a vein, harvest with the cross-hotbar and see another player move. Compare the Godot prototype against that same journey. |
| Shared world | Save a character and an escrowed item, restart and recover both exactly once. Compare SpacetimeDB with Rust ECS, Lightyear and PostgreSQL on the same 500-entity workload. Measure tick latency, memory and recovery. |
| Classes and combat | Play a frontline defender, mobile scout, tactical support, area arcanist or noncombat artisan. Combine target selection with active blocks, dodges and aimed attacks. The current three starter classes exercise only part of that design. |
| Progression | Keep separate class and specialization budgets. Test four permanent milestones. Swapping one capstone changes only three or four adjacent talents while preserving existing builds. |
| Player economy | Carry a shipment between local order books. Track quality from source through crafting, repairs and sale. Test fees, localized loss, specialization limits and player-run inns against inflation and monopolies. |
| Social play | Find a party by tags, language and pace. Test a 30–60 minute solo expedition, a duo route and a demanding group encounter independently. No recurring attendance requirement for permanent progress. |
| Living world | Keep people, caravans and resources moving outside view. Check new stories against dated facts, causal links and each character’s limited knowledge. Keep the simulation authoritative. |
| Regional scale | Keep friends together within EU, NA and APAC latency regions. Stress crowded borders and test handoff, prediction and rollback. Preserve place and ability names across chat translations and captions. |
| Portable rules | Load versioned WIT components. Replay identical inputs through precompiled WASM and Pulley without requiring runtime code generation. |
| Access and platforms | Verify remapping, an adjustable camera, scalable HUD, pings and visual plus audio cues. Then test web graphics, touch and one-handed layouts. Console SDKs and certification remain open. |
| Trust and operations | Audit economic flows and replay anomalies server-side. Give support read-only evidence and an independent review step. Require humans for serious disputes and sanctions. Run balance bots and accessibility checks before rollout. |

## Boundaries

The first playable build requires no generative AI service. Offline tools can propose lore and check consistency. Future translation, dialogue and support features need separate review for privacy, disclosure, cost and accuracy. A model cannot award loot or decide combat outcomes.

Players should be able to compete without buying power, progress or random rewards. No business model has been chosen. Art and audio need a source record and rights review before inclusion in the game.

[Architecture index](adr/README.md) · [Local setup](../README.md#play-locally)
