//! Run the pier journey against a disposable loopback zone.
use bevy::{
    prelude::*,
    time::{TimePlugin, TimeUpdateStrategy},
};
use gf_proto::{ClientIntent, PROTOCOL_VERSION, ServerMessage, read_frame, write_frame};
use gf_types::{AccountHandle, ClassId, FactionId, LineageId};
use std::{
    io,
    net::{Ipv4Addr, SocketAddr, TcpStream},
    time::Duration,
};

#[derive(Resource, Default)]
struct Journey {
    confirmed: usize,
    pending: Option<ClientIntent>,
}

fn choose_action(mut journey: ResMut<Journey>) {
    journey.pending = match journey.confirmed {
        0 => Some(ClientIntent::ProspectVein {
            vein_id: "pier".into(),
        }),
        1 => Some(ClientIntent::HarvestVein {
            vein_id: "pier".into(),
        }),
        2 => Some(ClientIntent::CraftRecipe {
            recipe_id: "recipe_ley_tonic_t1".into(),
        }),
        _ => None,
    };
}

fn client(hz: u16) -> io::Result<App> {
    if hz == 0 {
        return Err(io::Error::other("zero zone tick rate"));
    }
    let mut app = App::new();
    app.add_plugins(TimePlugin)
        .insert_resource(Time::<Fixed>::from_hz(f64::from(hz)))
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
        .init_resource::<Journey>()
        .add_systems(FixedUpdate, choose_action);
    app.update();
    Ok(app)
}

fn receive(socket: &mut TcpStream, step: usize) -> io::Result<u16> {
    for _ in 0..128 {
        match read_frame(socket)? {
            ServerMessage::Rejected { reason } => return Err(io::Error::other(reason)),
            ServerMessage::Welcome { tick_hz, .. } if step == 0 => return Ok(tick_hz),
            ServerMessage::Notice { text } if confirms(step, &text) => {
                println!("{text}");
                return Ok(0);
            }
            _ => {}
        }
    }
    Err(io::Error::other("zone did not confirm the action"))
}

fn confirms(step: usize, text: &str) -> bool {
    match step {
        1 => text.starts_with("Prospector Deed minted for pier! UUID="),
        2 => text.starts_with("Harvested 1 from pier"),
        3 => {
            text.starts_with("Crafted recipe_ley_tonic_t1")
                && text.ends_with("signed by Kestrel#1001)")
        }
        _ => false,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port = std::env::var("GF_TEST_PORT")?.parse::<u16>()?;
    let timeout = Duration::from_secs(3);
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut socket = TcpStream::connect_timeout(&addr, timeout)?;
    socket.set_read_timeout(Some(timeout))?;
    socket.set_write_timeout(Some(timeout))?;
    write_frame(
        &mut socket,
        &ClientIntent::Handshake {
            protocol_version: PROTOCOL_VERSION,
            account: AccountHandle::new("Kestrel", 1001)?,
            lineage: LineageId::Valen,
            class: ClassId::Arcanist,
            faction: FactionId::LeyConclave,
        },
    )?;
    let hz = receive(&mut socket, 0)?;
    let mut app = client(hz)?;
    for step in 1..=3 {
        app.update();
        let action = app
            .world_mut()
            .resource_mut::<Journey>()
            .pending
            .take()
            .ok_or("missing action")?;
        write_frame(&mut socket, &action)?;
        receive(&mut socket, step)?;
        app.world_mut().resource_mut::<Journey>().confirmed = step;
    }
    println!("Three confirmed actions at {hz} Hz");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_confirmation_advances_the_journey() -> io::Result<()> {
        let mut app = client(20)?;
        assert!(app.world().resource::<Journey>().pending.is_none());
        for _ in 0..3 {
            app.update();
            assert!(matches!(
                app.world().resource::<Journey>().pending,
                Some(ClientIntent::ProspectVein { .. })
            ));
        }
        assert_eq!(
            app.world().resource::<Time<Fixed>>().elapsed(),
            Duration::from_millis(150)
        );
        app.world_mut().resource_mut::<Journey>().confirmed = 3;
        app.update();
        assert!(app.world().resource::<Journey>().pending.is_none());
        Ok(())
    }
    #[test]
    fn reject_invalid_clock_and_wrong_maker() {
        assert!(client(0).is_err());
        assert!(!confirms(
            3,
            "Crafted recipe_ley_tonic_t1 (signed by Kestrel#1002)"
        ));
    }
}
