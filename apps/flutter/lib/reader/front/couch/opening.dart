import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../kit.dart';
import '../../library_session.dart';
import '../cover_faces.dart';
import '../parts.dart';
import '../seated_cover.dart';
import 'look.dart';

class CouchOpening extends StatelessWidget {
  const CouchOpening(
    this.session,
    this.book, {
    required this.children,
    this.peek = 232,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final List<Widget> children;
  final double peek;

  static const top = 138.0, cover = 676.0, widest = 560.0;

  @override
  Widget build(BuildContext context) {
    final height = MediaQuery.sizeOf(context).height - peek;
    return ConstrainedBox(
      constraints: BoxConstraints(minHeight: height),
      child: Padding(
        padding: const EdgeInsets.only(
          left: CouchSize.edge,
          right: CouchSize.edge + 84,
        ),
        child: Row(
          spacing: 90,
          children: [
            Expanded(
              child: Padding(
                padding: const EdgeInsets.only(top: top - 10, bottom: 20),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: children,
                ),
              ),
            ),
            Padding(
              padding: const EdgeInsets.only(top: top),
              child: _cover(),
            ),
          ],
        ),
      ),
    );
  }

  Widget _cover() {
    final face = CoverRef.of(book);
    return ExcludeSemantics(
      child: ValueListenableBuilder(
        valueListenable: CoverFaces.of(session).watch(face),
        builder: (context, known, child) => DecoratedBox(
          decoration: const BoxDecoration(
            boxShadow: [
              BoxShadow(
                color: Color(0x8f000000),
                blurRadius: 90,
                spreadRadius: -12,
                offset: Offset(0, 44),
              ),
            ],
          ),
          child: child,
        ),
        child: SeatedCover(session, face, cover, widest: widest),
      ),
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
      < 26 => 84.0,
      < 52 => 68.0,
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
            color: Tones.of(context).coverCaption,
            lines: 1,
          ),
          gap(8),
        ],
        Semantics(
          header: true,
          child: text(
            title,
            size,
            weight: FontWeight.w700,
            tracking: -size * .032,
            height: 1.06,
            lines: 3,
          ),
        ),
      ],
    );
  }
}

class CouchStanding extends StatelessWidget {
  const CouchStanding(this.line, this.share, {super.key});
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
          CouchSize.body,
          tracking: -.3,
          color: Tones.of(context).ink,
          lines: 2,
        ),
        if (percent != null && percent > 0) ...[
          gap(20),
          SizedBox(width: 520, child: PlaceLine(percent, height: 7)),
        ],
      ],
    );
  }
}
