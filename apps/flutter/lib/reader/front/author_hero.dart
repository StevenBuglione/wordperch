import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/browse.dart';
import '../../domain/portrait_place.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/hold_menu.dart';
import '../../ui/riding_title.dart';
import '../../ui/whole_words.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../phone_chrome.dart';
import '../wide/opening.dart';
import '../wide/parts.dart';
import 'about_sheet.dart';
import 'author_desk.dart';
import 'parts.dart';
import 'portrait.dart';

typedef SeenPortrait = ({PortraitPlace place, ImageProvider? image});

class AuthorPortraitWatch extends StatelessWidget {
  const AuthorPortraitWatch(
    this.session,
    this.author,
    this.builder, {
    super.key,
  });
  final LibrarySession session;
  final CollectionDetail author;
  final Widget Function(BuildContext context, SeenPortrait portrait) builder;

  static final _never = ValueNotifier(const PortraitPicture(settled: true));

  @override
  Widget build(BuildContext context) {
    final portrait = author.portrait;
    final place = portrait == null
        ? PortraitPlace.none
        : PortraitPlace.of(portrait.width, portrait.height);
    final ValueListenable<PortraitPicture> source =
        portrait == null || place == PortraitPlace.none
        ? _never
        : Portraits.of(session).watch(author.id, portrait.version);
    return ValueListenableBuilder(
      valueListenable: source,
      builder: (context, picture, _) => builder(context, (
        place: picture.settled && picture.image == null
            ? PortraitPlace.none
            : place,
        image: picture.image,
      )),
    );
  }
}

class AuthorOpening extends StatelessWidget {
  const AuthorOpening(
    this.session,
    this.author,
    this.portrait,
    this.standing, {
    required this.status,
    this.changes,
    this.beside,
    super.key,
  });
  final LibrarySession session;
  final CollectionDetail author;
  final SeenPortrait portrait;
  final String standing;
  final double status;
  final AuthorChanges? changes;
  final List<Widget>? beside;

  static const _height = 446.0;

  void _tell(BuildContext context) =>
      unawaited(showLife(context, session, author, changes: changes));

  VoidCallback? _held(
    BuildContext context,
    Widget lifted, {
    EdgeInsets? room,
  }) => switch (changes) {
    final all? => () => unawaited(all.hold(context, lifted, room: room)),
    null => null,
  };

  @override
  Widget build(BuildContext context) => switch (portrait.place) {
    _ when beside != null => _wide(context, beside!, WideOpening.name(context)),
    PortraitPlace.across => _across(context),
    PortraitPlace.round => _plain(context, [_round(context), gap(16)]),
    PortraitPlace.none => _plain(context, const []),
  };

  Widget _wide(BuildContext context, List<Widget> more, double size) => Padding(
    padding: displayOf(context).short
        ? EdgeInsets.only(top: status, bottom: 18)
        : EdgeInsets.only(top: status + 22, bottom: 36),
    child: FrontBeside(
      switch (portrait.place) {
        PortraitPlace.across => _framed(context),
        PortraitPlace.round => _round(context),
        PortraitPlace.none => null,
      },
      Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
            child: Builder(builder: (context) => _name(context, size: size)),
          ),
          ...more,
        ],
      ),
    ),
  );

  Widget _framed(BuildContext context) {
    final picture = author.portrait!;
    final height = WideOpening.large(context)
        ? 300.0
        : displayOf(context).short
        ? 170.0
        : 240.0;
    return _face(
      context,
      SizedBox(
        height: height,
        width: height * (picture.width / picture.height),
        child: ClipRRect(
          borderRadius: BorderRadius.circular(UiCorner.lifted),
          child: ColoredBox(
            color: tabFill(Tones.of(context)),
            child: switch (portrait.image) {
              final seen? => PortraitImage(seen, Alignment.topCenter),
              null => null,
            },
          ),
        ),
      ),
      radius: UiCorner.lifted,
    );
  }

  Widget _round(BuildContext context) => _face(
    context,
    RoundPortrait(
      portrait.image,
      PortraitPlace.roundSize(author.portrait!.width, author.portrait!.height),
    ),
    radius: UiCorner.floating,
  );

  Widget _face(BuildContext context, Widget face, {required double radius}) =>
      Builder(
        builder: (context) => Press(
          context.words.libraryPictureOf(author.name),
          () => _tell(context),
          face,
          onLongPress: _held(context, face, room: const EdgeInsets.all(8)),
          radius: radius,
          grow: false,
        ),
      );

  Widget _across(BuildContext context) => Stack(
    clipBehavior: Clip.none,
    children: [
      Positioned(
        left: 0,
        right: 0,
        top: 0,
        height: largeText(context) ? _height - 84 : _height,
        child: switch (portrait.image) {
          final picture? => PortraitAcross(picture),
          null => const SizedBox.expand(),
        },
      ),
      Positioned(
        left: 0,
        right: 0,
        top: PhoneChrome.statusOf(context),
        height:
            (largeText(context) ? 228 : 312) - PhoneChrome.statusOf(context),
        child: _HeldFace(
          context.words.libraryPictureOf(author.name),
          portrait.image,
          author.portrait!.width / author.portrait!.height,
          tell: () => _tell(context),
          changes: changes,
        ),
      ),
      Padding(
        padding: EdgeInsets.fromLTRB(
          UiEdge.page,
          largeText(context) ? 228 : 312,
          UiEdge.page,
          18,
        ),
        child: _name(context),
      ),
    ],
  );

  Widget _plain(BuildContext context, List<Widget> above) => Padding(
    padding: EdgeInsets.fromLTRB(UiEdge.page, status + 12, UiEdge.page, 24),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [...above, _name(context)],
    ),
  );

  Widget _name(BuildContext context, {double? size}) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      LargeTitle(
        Builder(
          builder: (context) => _written(context, size ?? PhoneText.page.size),
        ),
      ),
      gap(6),
      text(
        standing,
        PhoneText.body.size,
        color: quietOnTint(context),
        tracking: -.3,
      ),
    ],
  );

  Widget _written(BuildContext context, double size) {
    final name = MediaQuery.withClampedTextScaling(
      maxScaleFactor: 1.35,
      child: Builder(
        builder: (context) => WholeWords(
          author.name,
          size,
          room: pageRoom(context, 0),
          weight: FontWeight.w700,
          tracking: -1,
          height: 1.09,
        ),
      ),
    );
    final held = portrait.place == PortraitPlace.none
        ? _held(context, name)
        : null;
    return Semantics(
      header: true,
      onLongPress: held,
      child: HoldMenu(open: held, child: name),
    );
  }
}

class _HeldFace extends StatefulWidget {
  const _HeldFace(
    this.label,
    this.picture,
    this.shape, {
    required this.tell,
    required this.changes,
  });
  final String label;
  final ImageProvider? picture;
  final double shape;
  final VoidCallback tell;
  final AuthorChanges? changes;

  @override
  State<_HeldFace> createState() => _HeldFaceState();
}

class _HeldFaceState extends State<_HeldFace> {
  final _card = GlobalKey();

  void _hold(AuthorChanges changes, ImageProvider picture) {
    final card = _card.currentContext;
    if (card == null) return;
    unawaited(
      changes.hold(
        card,
        ClipRRect(
          borderRadius: BorderRadius.circular(UiCorner.lifted),
          child: PortraitImage(picture, Alignment.topCenter),
        ),
        room: EdgeInsets.zero,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final held = switch ((widget.changes, widget.picture)) {
      (final changes?, final picture?) => () => _hold(changes, picture),
      _ => null,
    };
    return Semantics(
      button: true,
      image: true,
      label: widget.label,
      onLongPress: held,
      child: HoldMenu(
        open: held,
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: widget.tell,
          child: Center(
            child: AspectRatio(
              key: _card,
              aspectRatio: widget.shape.clamp(.6, 1.4),
              child: const SizedBox.expand(),
            ),
          ),
        ),
      ),
    );
  }
}
