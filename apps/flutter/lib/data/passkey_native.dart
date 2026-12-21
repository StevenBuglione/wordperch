import 'api.dart';

bool supportsPasskeys(Uri server) => false;

Future<Json> usePasskey(Uri server, Json options, {required bool create}) =>
    throw UnsupportedError('Use a browser on the server’s secure origin.');
