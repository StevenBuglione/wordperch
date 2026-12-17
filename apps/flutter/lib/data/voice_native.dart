import 'dart:async';
import 'dart:io';
import 'voice_wire.dart';

/// A socket upgrade must never forward the server's cookie on a redirect.
/// WebSocket.connect uses openUrl for the upgrade, then owns the socket.
class _Upgrade implements HttpClient {
  final client = HttpClient();
  @override
  Future<HttpClientRequest> openUrl(String method, Uri url) async {
    return (await client.openUrl(method, url))..followRedirects = false;
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

Future<void> connectVoice(
  VoiceChannel channel,
  Uri address,
  String? cookie,
) async {
  if (cookie == null || cookie.isEmpty) throw StateError('No reader');
  final upgrade = _Upgrade();
  channel.disconnect = () => upgrade.client.close(force: true);
  final socket = await WebSocket.connect(
    address
        .replace(scheme: address.scheme == 'https' ? 'wss' : 'ws')
        .toString(),
    customClient: upgrade,
    headers: {HttpHeaders.cookieHeader: cookie, 'Origin': address.origin},
  );
  upgrade.client.close();
  if (channel.closed) {
    await socket.close();
    return;
  }
  channel.disconnect = () {
    unawaited(socket.close());
  };
  channel.write = socket.add;
  socket.cast<Object>().listen(
    channel.receive,
    onError: (Object _) => channel.close(),
    onDone: channel.close,
    cancelOnError: true,
  );
}
