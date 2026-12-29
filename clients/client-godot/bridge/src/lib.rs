//! Typed frames for the native Godot shell. No simulation or engine state crosses threads.
use gf_proto::{ClientIntent, MAX_FRAME_BYTES, PROTOCOL_VERSION, ServerMessage, write_frame};
use gf_types::{AccountHandle, ClassId, FactionId, LineageId, Tick};
use godot::prelude::*;

struct FrontierExtension;

// SAFETY: godot-rust owns registration and the default lifecycle. The extension
// has no custom initialization hooks, raw pointers or background engine calls.
#[gdextension]
unsafe impl ExtensionLibrary for FrontierExtension {}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct FrontierWire {
    tick: u64,
}

fn encode(intent: &ClientIntent) -> PackedByteArray {
    let mut buffer = Vec::new();
    if let Err(error) = write_frame(&mut buffer, intent) {
        godot_error!("Cannot encode intent: {error}");
        return PackedByteArray::new();
    }
    PackedByteArray::from(buffer.as_slice())
}

#[godot_api]
impl FrontierWire {
    #[func]
    fn handshake(&self, name: GString) -> PackedByteArray {
        let Ok(account) = AccountHandle::new(name.to_string(), 1001) else {
            return PackedByteArray::new();
        };
        encode(&ClientIntent::Handshake {
            protocol_version: PROTOCOL_VERSION,
            account,
            lineage: LineageId::Valen,
            class: ClassId::Arcanist,
            faction: FactionId::LeyConclave,
        })
    }

    #[func]
    fn walk(&mut self, east: i32, south: i32) -> PackedByteArray {
        self.tick = self.tick.saturating_add(1);
        encode(&ClientIntent::MoveInput {
            client_tick: Tick(self.tick),
            dx_mm: east,
            dz_mm: south,
        })
    }

    #[func]
    fn action(&self, key: GString, target: GString) -> PackedByteArray {
        let id = target.to_string();
        let intent = match key.to_string().as_str() {
            "rest" => ClientIntent::RestAtHearth,
            "harvest" => ClientIntent::HarvestVein { vein_id: id },
            "prospect" => ClientIntent::ProspectVein { vein_id: id },
            "craft" => ClientIntent::CraftRecipe { recipe_id: id },
            _ => return PackedByteArray::new(),
        };
        encode(&intent)
    }

    #[func]
    fn frame_limit(&self) -> i64 {
        MAX_FRAME_BYTES as i64
    }

    #[func]
    fn decode(&self, data: PackedByteArray) -> GString {
        if data.len() > MAX_FRAME_BYTES {
            return GString::new();
        }
        match serde_json::from_slice::<ServerMessage>(data.as_slice()) {
            Ok(_) => data.get_string_from_utf8(),
            Err(err) => {
                godot_error!("Invalid server message: {err}");
                GString::new()
            }
        }
    }
}
