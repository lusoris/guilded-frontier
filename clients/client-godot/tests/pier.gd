extends SceneTree
var peer = StreamPeerTCP.new()
var wire = FrontierWire.new()
var deadline = Time.get_ticks_msec() + 12000
var size = 0
var step = 0
func _initialize():
    peer.big_endian = true
    if peer.connect_to_host("127.0.0.1", int(OS.get_environment("GF_TEST_PORT"))) != OK:
        quit(1)
func _process(_delta):
    if Time.get_ticks_msec() >= deadline or peer.poll() != OK:
        print("Timeout or transport error at step ", step)
        quit(2)
        return true
    var status = peer.get_status()
    if status == StreamPeerTCP.STATUS_CONNECTING:
        return false
    if status != StreamPeerTCP.STATUS_CONNECTED:
        print("Disconnected at step ", step)
        quit(2)
        return true
    if step == 0:
        var packet = wire.handshake("Kestrel")
        if packet.is_empty() or peer.put_data(packet) != OK:
            print("Could not send handshake")
            quit(3)
            return true
        step = 1
    if size == 0 and peer.get_available_bytes() >= 4:
        size = peer.get_u32()
        if size <= 0 or size > wire.frame_limit():
            quit(4)
            return true
    if size == 0 or peer.get_available_bytes() < size:
        return false
    var data = peer.get_data(size)
    size = 0
    if data[0] != OK:
        quit(5)
        return true
    var decoded = wire.decode(data[1])
    var message = JSON.parse_string(decoded)
    if not message is Dictionary or message.has("Rejected"):
        print(decoded)
        quit(6)
        return true
    var text = message.get("Notice", {}).get("text", "")
    if step == 1 and message.has("Welcome"):
        return send_action("prospect", "pier")
    if step == 2 and text.begins_with("Prospector Deed minted for pier! UUID="):
        print(text)
        return send_action("harvest", "pier")
    if step == 3 and text.begins_with("Harvested 1 from pier"):
        print(text)
        return send_action("craft", "recipe_ley_tonic_t1")
    if step == 4 and text.begins_with("Crafted recipe_ley_tonic_t1") and text.ends_with("signed by Kestrel#1001)"):
        print(text)
        quit(0)
        return true
    return false

func send_action(action: String, target: String) -> bool:
    var packet = wire.action(action, target)
    if packet.is_empty() or peer.put_data(packet) != OK:
        quit(7)
        return true
    step += 1
    return false
