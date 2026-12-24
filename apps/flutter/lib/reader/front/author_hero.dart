import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/browse.dart';
import '../../domain/portrait_place.dart';
import '../../kit.dart';
import '../../ui/riding_title.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'about_sheet.dart';
import 'authors_list.dart';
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
    super.key,
  });
  final LibrarySession session;
  final CollectionDetail author;
  final SeenPortrait portrait;
  final String standing;
  final double status;

  static const _height = 446.0;

  @override
  Widget build(BuildContext context) => switch (portrait.place) {
    PortraitPlace.across => _across(context),
    PortraitPlace.round => _plain(context, [
      Press(
        context.words.libraryPictureOf(author.name),
        () => showLife(context, session, author),
        RoundPortrait(
          portrait.image,
          PortraitPlace.roundSize(
            author.portrait!.width,
            author.portrait!.height,
          ),
        ),
        radius: UiCorner.floating,
        grow: false,
      ),
      gap(16),
    ]),
    PortraitPlace.none => _plain(context, const []),
  };

  Widget _across(BuildContext context) => Stack(
    clipBehavior: Clip.none,
    children: [
      Positioned(
        left: 0,
        right: 0,
        top: 0,
        height: largeText(context) ? _height - 84 : _height,
        child: Semantics(
          button: true,
          image: true,
          label: context.words.libraryPictureOf(author.name),
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: () => showLife(context, session, author),
            child: switch (portrait.image) {
              final picture? => PortraitAcross(picture),
              null => const SizedBox.expand(),
            },
          ),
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

  Widget _name(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      LargeTitle(
        MediaQuery.withClampedTextScaling(
          maxScaleFactor: 1.35,
          child: Semantics(
            header: true,
            child: WrittenName(author.name, author.name.length > 22 ? 36 : 42),
          ),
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
}
