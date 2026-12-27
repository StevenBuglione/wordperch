import 'package:material_ui/material_ui.dart';

import '../../data/api/models.g.dart' show MarketplaceRelease;
import '../admin/decision_sheet.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';

String _origin(ReaderStrings w, MarketplaceRelease release) {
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
    PhoneRow(
      context.words.marketSource,
      subtitle: _origin(context.words, release),
    ),
  ]);
}

Future<bool> reviewRelease(
  BuildContext context,
  MarketplaceRelease release, {
  required String title,
  required String version,
  required Worded confirm,
  required List<String> permissions,
  required List<String> additions,
  String? program,
  String? maker,
}) => showDecision(
  context,
  (_) => '$title · $version',
  (w) => [_origin(w, release), ?maker],
  confirm,
  points: (w) => [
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
