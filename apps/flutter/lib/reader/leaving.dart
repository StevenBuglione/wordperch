import 'package:cupertino_ui/cupertino_ui.dart';
import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../kit.dart';
import '../ui/dialog_choice.dart';
import '../ui/spoken_barrier.dart';
import '../ui/typography.dart' show dialogWords;
import 'components.dart';
import 'i18n/language.dart';

Uri? outsideAddress(String? written) {
  final address = Uri.tryParse(written?.trim() ?? '');
  if (address == null ||
      !address.isScheme('https') && !address.isScheme('http') ||
      address.host.isEmpty ||
      address.userInfo.isNotEmpty) {
    return null;
  }
  return address;
}

Future<void> leaveFor(BuildContext context, Uri address) async {
  if (!await _agreed(context, address)) return;
  try {
    if (await launchUrl(address, mode: LaunchMode.externalApplication)) return;
  } on Object catch (_) {}
  if (context.mounted) toast(context, context.words.clientCouldnTOpenTheLink);
}

Future<bool> _agreed(BuildContext context, Uri address) async {
  final words = context.words;
  if (displayOf(context).mobile) {
    return await showCupertinoDialog<bool>(
          context: context,
          builder: (c) => CupertinoAlertDialog(
            title: dialogWords(words.addressOpen),
            content: _written(address),
            actions: [
              DialogChoice(
                isDefaultAction: true,
                onPressed: () => Navigator.of(c).pop(false),
                child: dialogWords(words.commonCancel),
              ),
              DialogChoice(
                onPressed: () => Navigator.of(c).pop(true),
                child: dialogWords(words.aiOpen),
              ),
            ],
          ),
        ) ??
        false;
  }
  return await showSpokenDialog<bool>(
        context: context,
        builder: (c) => AlertDialog(
          title: Text(words.addressOpen),
          content: SingleChildScrollView(child: _written(address)),
          actions: [
            TextButton(
              autofocus: true,
              onPressed: () => Navigator.of(c).pop(false),
              child: Text(words.commonCancel),
            ),
            TextButton(
              onPressed: () => Navigator.of(c).pop(true),
              child: Text(words.aiOpen),
            ),
          ],
        ),
      ) ??
      false;
}

Widget _written(Uri address) => Directionality(
  textDirection: TextDirection.ltr,
  child: dialogWords('$address'),
);
