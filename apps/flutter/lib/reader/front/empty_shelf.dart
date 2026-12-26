import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/arrival.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../i18n/language.dart';
import '../library_notice.dart';
import '../library_session.dart';
import 'parts.dart';

class EmptyShelf extends StatelessWidget {
  const EmptyShelf(this.session, {this.add, this.arriving, super.key});
  final LibrarySession session;
  final Arrival? arriving;
  final VoidCallback? add;

  @override
  Widget build(BuildContext context) => arriving == null
      ? _settled(context)
      : FutureBuilder(
          future: session.home,
          builder: (context, found) => Padding(
            padding: EdgeInsets.fromLTRB(
              24,
              largeText(context) || displayOf(context).short ? 40 : 190,
              24,
              24,
            ),
            child: Center(
              child: LibraryNotice(
                session,
                home: found.data,
                arriving: arriving,
              ),
            ),
          ),
        );

  Widget _settled(BuildContext context) => FutureBuilder(
    future: (session.home, session.admin).wait,
    builder: (context, found) {
      final home = found.data?.$1;
      if (found.hasError || home != null && (home.noLibrary || home.offline)) {
        return Padding(
          padding: const EdgeInsets.fromLTRB(24, 60, 24, 24),
          child: Center(
            child: LibraryNotice(session, home: home, failed: found.hasError),
          ),
        );
      }
      return _Empty(
        add ??
            (found.data?.$2 == true
                ? () => unawaited(openOwnerLibraries(context, session))
                : null),
        session.refresh,
      );
    },
  );
}

class LateLine extends StatelessWidget {
  const LateLine(this.arriving, {super.key});
  final Arrival arriving;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(UiEdge.page, 0, UiEdge.page, 16),
    child: Semantics(
      liveRegion: true,
      child: text(
        arrivingTitle(context.words, arriving),
        PhoneText.second.size,
        color: quiet(context),
        tracking: -.2,
        lines: largeText(context) ? 4 : 2,
      ),
    ),
  );
}

class _Empty extends StatelessWidget {
  const _Empty(this.add, this.again);
  final VoidCallback again;
  final VoidCallback? add;

  @override
  Widget build(BuildContext context) {
    final short = displayOf(context).short;
    if (short && largeText(context)) {
      return Padding(
        padding: const EdgeInsets.fromLTRB(UiEdge.page, 6, UiEdge.page, 0),
        child: _words(context, TextAlign.start),
      );
    }
    if (short) {
      return Padding(
        padding: const EdgeInsets.fromLTRB(UiEdge.page, 34, UiEdge.page, 0),
        child: Row(
          mainAxisAlignment: MainAxisAlignment.center,
          spacing: 44,
          children: [
            const _BareShelf(),
            Flexible(child: _words(context, TextAlign.start)),
          ],
        ),
      );
    }
    return Column(
      children: [
        gap(largeText(context) ? 40 : 150),
        const _BareShelf(),
        gap(28),
        _words(context, TextAlign.center),
      ],
    );
  }

  Widget _words(BuildContext context, TextAlign align) {
    final words = context.words;
    final centered = align == TextAlign.center;
    EdgeInsets room(double side) =>
        EdgeInsets.symmetric(horizontal: centered ? side : 0);
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: centered
          ? CrossAxisAlignment.center
          : CrossAxisAlignment.start,
      children: [
        Padding(
          padding: room(UiEdge.page),
          child: Semantics(
            header: true,
            child: text(
              words.libraryNoBooks,
              PhoneText.title.size,
              weight: FontWeight.w700,
              tracking: -.8,
              align: align,
            ),
          ),
        ),
        gap(6),
        Padding(
          padding: room(44),
          child: text(
            add == null ? words.accessNoBooks : words.libraryAddBooksNote,
            PhoneText.body.size,
            align: align,
            color: quiet(context),
            tracking: -.3,
          ),
        ),
        gap(centered ? 24 : 18),
        if (add case final run?)
          FrontButton(words.libraryAddBooks, run, icon: null)
        else
          FrontButton(words.libraryCheckAgain, again, icon: null),
      ],
    );
  }
}

class _BareShelf extends StatelessWidget {
  const _BareShelf();

  @override
  Widget build(BuildContext context) {
    final line = Tones.of(context).ink.withValues(alpha: .22);
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Row(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.end,
          spacing: 12,
          children: [
            for (final (width, height) in const [
              (62.0, 94.0),
              (82.0, 126.0),
              (70.0, 104.0),
            ])
              Container(
                width: width,
                height: height,
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(UiCorner.small),
                  border: Border.all(color: line, width: 1.2),
                ),
              ),
          ],
        ),
        Container(width: 262, height: 1.2, color: line),
      ],
    );
  }
}
