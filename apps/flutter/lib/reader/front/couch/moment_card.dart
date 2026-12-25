import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../kit.dart';
import '../../../ui/book_cloth.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/standing.dart';
import '../../library_session.dart';
import 'look.dart';
import 'poster.dart';

class MomentCard extends StatelessWidget {
  const MomentCard(
    this.session,
    this.title, {
    required this.says,
    required this.open,
    required this.child,
    this.book,
    this.hold,
    this.least = 250,
    super.key,
  });
  final LibrarySession session;
  final String title, says;
  final CoverRef? book;
  final VoidCallback open;
  final void Function(BuildContext card)? hold;
  final double least;
  final Widget child;

  static const _corner = 26.0;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(bottom: 74),
    child: CouchBand(
      room: 340,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          CouchHeading(title),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: CouchSize.edge),
            child: Builder(
              builder: (card) => Press(
                says,
                open,
                Lifted(
                  radius: _corner,
                  by: 1.025,
                  shine: false,
                  child: _face(card),
                ),
                onLongPress: hold == null ? null : () => hold!(card),
                radius: _corner,
                look: FocusLook.own,
              ),
            ),
          ),
        ],
      ),
    ),
  );

  Widget _face(BuildContext context) => ClipRRect(
    borderRadius: BorderRadius.circular(_corner),
    child: Stack(
      children: [
        Positioned.fill(child: _ground(context)),
        ConstrainedBox(
          constraints: BoxConstraints(
            minHeight: least,
            minWidth: double.infinity,
          ),
          child: Standing(false, child: child),
        ),
      ],
    ),
  );

  Widget _ground(BuildContext context) {
    final cover = book;
    if (cover == null) {
      return ColoredBox(color: Tones.of(context).ink.withValues(alpha: .08));
    }
    return Stack(
      fit: StackFit.expand,
      children: [
        ColoredBox(
          color: BookCloth.of(cover.title).ground,
          child: cover.drawn
              ? null
              : SoftCover(session, cover, light: .62, fit: BoxFit.cover),
        ),
        const DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              colors: [Color(0x75000000), Color(0x52000000)],
            ),
          ),
        ),
      ],
    );
  }
}
