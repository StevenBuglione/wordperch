import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../linked_libraries.dart';
import '../wide/room.dart';
import 'couch/look.dart';
import 'parts.dart';

String unlinkedTitle(ReaderStrings w, List<String> libraries) =>
    switch (libraries) {
      [final one] => w.libraryUnlinkedOne(one),
      [final one, final two] => w.libraryUnlinkedTwo(one, two),
      _ => w.libraryUnlinkedSome,
    };

double homeEdge(BuildContext context) =>
    displayOf(context).abreast ? WideRoom.sideOf(context) : UiEdge.page;

class LinkAgainLine extends StatelessWidget {
  const LinkAgainLine(this.session, this.libraries, {super.key});
  final LibrarySession session;
  final List<String> libraries;

  @override
  Widget build(BuildContext context) {
    final w = context.words, large = largeText(context);
    final abreast = displayOf(context).abreast, edge = homeEdge(context);
    final line = Semantics(
      liveRegion: true,
      child: text(
        unlinkedTitle(w, libraries),
        PhoneText.second.size,
        color: quiet(context),
        tracking: -.2,
        lines: large ? 4 : 2,
      ),
    );
    final again = action(
      w.libraryUnlinkedReconnect,
      null,
      () => unawaited(linkLibrariesAgain(context, session)),
      flat: true,
      tint: Tones.of(context).accent,
    );
    return Padding(
      padding: EdgeInsets.fromLTRB(edge, 4, edge - 7, 4),
      child: Row(
        crossAxisAlignment: large
            ? CrossAxisAlignment.start
            : CrossAxisAlignment.center,
        spacing: 10,
        children: [
          WpGlyph(Icons.link_off, size: 20, color: quiet(context)),
          Flexible(
            fit: abreast ? FlexFit.loose : FlexFit.tight,
            child: large
                ? Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      line,
                      Transform.translate(
                        offset: const Offset(-7, 0),
                        child: again,
                      ),
                    ],
                  )
                : line,
          ),
          if (!large) again,
        ],
      ),
    );
  }
}

class CouchLinkAgain extends StatelessWidget {
  const CouchLinkAgain(this.libraries, {super.key});
  final List<String> libraries;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return CouchNote(
      w.libraryUnlinkedOnPhone(unlinkedTitle(w, libraries)),
      icon: Icons.link_off,
    );
  }
}
