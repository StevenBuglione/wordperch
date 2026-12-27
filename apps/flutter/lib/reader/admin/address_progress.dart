import 'package:material_ui/material_ui.dart';

import '../../data/api/models.g.dart';
import '../i18n/language.dart';
import '../intelligence/sign_in.dart' show openProvider;
import '../settings/phone_rows.dart';
import 'address_words.dart';
import 'common.dart';

class AddressProgress extends StatelessWidget {
  const AddressProgress(
    this.address, {
    required this.away,
    required this.stop,
    super.key,
  });
  final ServerAddress address;
  final bool away;
  final VoidCallback? stop;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final step = away
        ? (title: w.addressAway, note: w.addressAwayNote)
        : addressStep(w, address.phase);
    final link = away ? null : Uri.tryParse(address.link ?? '');
    return Padding(
      padding: const EdgeInsets.fromLTRB(12, 48, 12, 24),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Semantics(
            container: true,
            liveRegion: true,
            header: true,
            child: Column(
              children: [
                text(
                  step.title,
                  23,
                  bold: true,
                  align: TextAlign.center,
                  phone: PhoneText.heading,
                ),
                gap(10),
                text(
                  step.note,
                  PhoneType.row,
                  color: muted,
                  tracking: -.12,
                  height: 1.35,
                  align: TextAlign.center,
                ),
              ],
            ),
          ),
          gap(26),
          ClipRRect(
            borderRadius: BorderRadius.circular(3),
            child: LinearProgressIndicator(
              value: address.percent.clamp(0, 100) / 100,
              minHeight: 6,
              semanticsLabel: w.addressTitle,
            ),
          ),
          gap(30),
          if (link != null && link.hasScheme)
            FilledButton(
              onPressed: () => openProvider(context, link),
              child: Text(w.addressOpenTailscale),
            ),
          if (stop != null) ...[
            gap(4),
            TextButton(
              style: TextButton.styleFrom(alignment: Alignment.center),
              onPressed: stop,
              child: Text(w.addressStop),
            ),
          ],
        ],
      ),
    );
  }
}
