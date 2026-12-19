import 'package:url_launcher/url_launcher.dart';

import 'api.dart';

Future<void> openDownload(Uri target) async {
  if (!await launchUrl(target, mode: LaunchMode.externalApplication)) {
    throw const ApiFailure(0, 'open_failed');
  }
}
