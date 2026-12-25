import 'package:material_ui/material_ui.dart';

import '../../data/api/models.g.dart' show MarketplaceRelease;
import '../admin/decision_sheet.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';

String _origin(BuildContext context, MarketplaceRelease release) {
  final w = context.words;
  final channel = switch (release.channel) {
    'bundled' => w.marketBundled,
    'catalog' => w.marketCatalog,
    _ => release.channel,
  };
  return '${release.source} · $channel';
}

class ReleaseOrigin extends StatelessWidget {
  const ReleaseOrigin(this.release, {super.key});
  final MarketplaceRelease release;

  @override
  Widget build(BuildContext context) => PhoneGroup([
    PhoneRow(context.words.marketSource, subtitle: _origin(context, release)),
  ]);
}

Future<bool> reviewRelease(
  BuildContext context,
  MarketplaceRelease release, {
  required String title,
  required String version,
  required String confirm,
  required List<String> permissions,
  required List<String> additions,
  String? program,
  String? maker,
}) {
  final w = context.words;
  return showDecision(
    context,
    '$title · $version',
    [_origin(context, release), ?maker],
    confirm,
    points: [
      if (program != null) (title: w.marketProgramRequired, text: program),
      if (additions.isNotEmpty)
        (title: w.marketAsksNew, text: additions.join('\n')),
      (
        title: w.marketGrants,
        text: permissions.isEmpty ? w.marketNoGrants : permissions.join('\n'),
      ),
      if (release.signer.isNotEmpty)
        (title: w.marketSigner, text: release.signer),
      (title: w.marketFingerprint, text: release.digest),
    ],
  );
}
