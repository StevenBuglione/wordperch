import 'package:material_ui/material_ui.dart';

import '../../data/access.dart' show serverPlace;
import '../../data/api.dart';
import '../../data/reader_link.dart';
import '../../ui/scan_code.dart';
import '../../ui/tones.dart';
import '../../ui/typography.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';

class ConnectPhonePage extends StatelessWidget {
  const ConnectPhonePage(this.api, {super.key});
  final Api api;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tones = Tones.of(context);
    Widget line(String words, Color color, {FontWeight? weight}) => Text(
      words,
      textAlign: TextAlign.center,
      style: type(17, height: 1.4, weight: weight, color: color),
    );
    return PhoneSettingsPage(w.devicesConnectPhone, [
      Padding(
        padding: const EdgeInsets.fromLTRB(20, 16, 20, 24),
        child: Column(
          spacing: 20,
          children: [
            ClipRRect(
              borderRadius: BorderRadius.circular(18),
              child: ScanCode(
                readerLink(api).toString(),
                w.devicesConnectPhoneCode,
                side: 236,
              ),
            ),
            line(serverPlace(api.server), tones.ink, weight: FontWeight.w600),
            line(w.devicesConnectPhoneNote, tones.secondary),
          ],
        ),
      ),
    ]);
  }
}
