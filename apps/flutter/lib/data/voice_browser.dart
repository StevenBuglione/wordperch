import 'dart:async';
import 'dart:js_interop';
import 'dart:typed_data';

import 'package:web/web.dart' as web;

import 'voice_wire.dart';

Future<void> connectVoice(VoiceChannel channel, Uri address, String? cookie) {
  if (address.origin != Uri.base.origin || cookie != null) {
    throw StateError('Wrong server');
  }
  final ready = Completer<void>();
  final socket = web.WebSocket(
    address
        .replace(scheme: address.scheme == 'https' ? 'wss' : 'ws')
        .toString(),
  )..binaryType = 'arraybuffer';
  channel.disconnect = () {
    if (!ready.isCompleted) ready.completeError(StateError('Disconnected'));
    socket.onopen = null;
    socket.onclose = null;
    socket.onerror = null;
    socket.onmessage = null;
    socket.close();
  };
  channel.write = (message) => socket.send(
    message is String ? message.toJS : (message as Uint8List).toJS,
  );
  socket.onopen = ((web.Event _) {
    ready.complete();
  }).toJS;
  socket.onmessage = ((web.MessageEvent event) {
    final data = event.data;
    if (data.isA<JSString>()) channel.receive((data as JSString).toDart);
    if (data.isA<JSArrayBuffer>()) {
      channel.receive((data as JSArrayBuffer).toDart.asUint8List());
    }
  }).toJS;
  socket.onerror = ((web.Event _) {
    channel.close();
  }).toJS;
  socket.onclose = ((web.Event _) {
    channel.close();
  }).toJS;
  return ready.future;
}
