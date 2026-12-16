import 'package:web/web.dart' as web;
import 'api.dart';

/// Keep the reader in place even when WebKit can display the MIME type.
Future<void> openDownload(Uri target) async {
  if (target.origin != web.window.location.origin) {
    throw const ApiFailure(403, 'invalid_response');
  }
  final link = web.HTMLAnchorElement()
    ..href = target.toString()
    ..download = ''
    ..referrerPolicy = 'no-referrer'
    ..style.display = 'none';
  web.document.body!.appendChild(link);
  try {
    link.click();
  } finally {
    link.remove();
  }
}
