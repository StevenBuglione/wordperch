import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../library_session.dart';
import '../seated_cover.dart';
import 'look.dart';

class CouchOpening extends StatelessWidget {
  const CouchOpening(
    this.session,
    this.book, {
    required this.title,
    required this.facts,
    required this.ways,
    this.over,
    this.said,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final String title, facts;
  final String? over;
  final Widget? said;
  final Widget ways;

  static const cover = 560.0;

  @override
  Widget build(BuildContext context) => CouchBand(
    child: Padding(
      padding: const EdgeInsets.fromLTRB(150, 174, CouchSize.edge, 86),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.end,
        spacing: 96,
        children: [
          DecoratedBox(
            decoration: const BoxDecoration(
              boxShadow: [
                BoxShadow(
                  color: Color(0x80000000),
                  blurRadius: 70,
                  offset: Offset(0, 30),
                ),
              ],
            ),
            child: SeatedCover(
              session,
              CoverRef.of(book),
              cover,
              widest: 620,
              marked: false,
            ),
          ),
          Expanded(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                if (over case final line?) ...[
                  text(
                    line,
                    27,
                    weight: FontWeight.w600,
                    tracking: -.3,
                    color: onLight(context),
                    lines: 1,
                  ),
                  gap(8),
                ],
                _title(),
                gap(16),
                text(
                  facts,
                  27,
                  weight: FontWeight.w500,
                  tracking: -.3,
                  color: onLight(context),
                  lines: 1,
                ),
                if (said case final words?) ...[gap(10), words],
                gap(28),
                ways,
              ],
            ),
          ),
        ],
      ),
    ),
  );

  Widget _title() {
    final size = switch (title.length) {
      < 24 => 84.0,
      < 44 => 68.0,
      _ => 54.0,
    };
    return Semantics(
      header: true,
      child: text(
        title,
        size,
        weight: FontWeight.w700,
        tracking: -size * .033,
        height: 1.04,
        lines: 2,
      ),
    );
  }
}

Color onLight(BuildContext context) =>
    Tones.of(context).ink.withValues(alpha: .84);
