import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/standing.dart';
import '../../library_session.dart';
import '../../shelves.dart';
import '../parts.dart';
import 'look.dart';
import 'standee.dart';

class CouchOpening extends StatelessWidget {
  const CouchOpening(
    this.session,
    this.book, {
    required this.words,
    required this.ways,
    this.name,
    this.details,
    this.below = 60,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final List<Widget> words;
  final Widget ways;
  final String? name;
  final BookAction? details;
  final double below;

  static const top = 148.0, cover = 664.0;
  static const widest = 500.0;

  @override
  Widget build(BuildContext context) => CouchBand(
    child: Padding(
      padding: EdgeInsets.fromLTRB(150, top, CouchSize.edge, below),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.end,
        children: [
          _cover(context),
          const SizedBox(width: 92),
          Expanded(
            child: ConstrainedBox(
              constraints: const BoxConstraints(minHeight: cover),
              child: Column(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Padding(
                    padding: const EdgeInsets.only(top: 14, bottom: 28),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: words,
                    ),
                  ),
                  ways,
                ],
              ),
            ),
          ),
        ],
      ),
    ),
  );

  Widget _cover(BuildContext context) {
    final standing = Standee(session, CoverRef.of(book), cover, widest: widest);
    final open = details;
    if (open == null) return ExcludeSemantics(child: standing);
    return Press(
      name ?? book.title,
      () => open(book),
      standing,
      look: FocusLook.own,
    );
  }
}

class CouchTitle extends StatelessWidget {
  const CouchTitle(this.title, {this.over, super.key});
  final String title;
  final String? over;

  @override
  Widget build(BuildContext context) {
    final size = switch (title.length) {
      < 22 => 96.0,
      < 44 => 72.0,
      _ => 54.0,
    };
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (over case final line?) ...[
          text(
            line,
            CouchSize.body,
            weight: FontWeight.w600,
            tracking: -.4,
            color: onLight(context),
            lines: 1,
          ),
          gap(4),
        ],
        Semantics(
          header: true,
          child: text(
            title,
            size,
            weight: FontWeight.w700,
            tracking: -size * .034,
            height: 1.06,
            lines: 2,
          ),
        ),
      ],
    );
  }
}

Color onLight(BuildContext context) =>
    Tones.of(context).ink.withValues(alpha: .87);

class CouchPlace extends StatelessWidget {
  const CouchPlace(this.line, this.share, {super.key});
  final String line;
  final int? share;

  @override
  Widget build(BuildContext context) {
    final percent = share;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(
          line,
          32,
          weight: FontWeight.w500,
          tracking: -.5,
          color: onLight(context),
          lines: 1,
        ),
        if (percent != null && percent > 0) ...[
          gap(18),
          SizedBox(width: 520, child: PlaceLine(percent, height: 7)),
        ],
      ],
    );
  }
}
