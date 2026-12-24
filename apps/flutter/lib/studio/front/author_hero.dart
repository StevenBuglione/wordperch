import 'package:material_ui/material_ui.dart';

import '../../domain/portrait_place.dart';
import '../../kit.dart';
import '../../ui/riding_title.dart';
import 'about_sheet.dart';
import 'group_parts.dart';
import 'groups.dart';
import 'lives.dart';
import 'pieces.dart';
import 'portrait.dart';

class AuthorOpening extends StatelessWidget {
  const AuthorOpening(
    this.author,
    this.standing, {
    required this.status,
    super.key,
  });
  final FrontAuthor author;
  final String standing;
  final double status;

  static const _height = 446.0;

  @override
  Widget build(BuildContext context) {
    final portrait = lives[author.name]?.portrait;
    final picture = Portraits.of(context, portrait);
    final place = picture == null ? PortraitPlace.none : portrait!.place;
    return switch (place) {
      PortraitPlace.across => Stack(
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
              label: 'Picture of ${author.name}',
              child: GestureDetector(
                onTap: () => _credit(context),
                child: PortraitAcross(picture!),
              ),
            ),
          ),
          Padding(
            padding: EdgeInsets.fromLTRB(
              pageEdge,
              largeText(context) ? 228 : 312,
              pageEdge,
              18,
            ),
            child: _name(context),
          ),
        ],
      ),
      _ => Padding(
        padding: EdgeInsets.fromLTRB(pageEdge, status + 12, pageEdge, 24),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            if (place == PortraitPlace.round) ...[
              Press(
                'Picture of ${author.name}',
                () => _credit(context),
                RoundPortrait(picture!, portrait!.round),
                grow: false,
              ),
              gap(16),
            ],
            _name(context),
          ],
        ),
      ),
    };
  }

  void _credit(BuildContext context) =>
      showLife(context, author.name, lives[author.name]!);

  Widget _name(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      LargeTitle(
        MediaQuery.withClampedTextScaling(
          maxScaleFactor: 1.35,
          child: Semantics(
            header: true,
            child: WriterName(author.filed, author.name.length > 22 ? 36 : 42),
          ),
        ),
      ),
      gap(6),
      text(standing, 17, color: quietOnTint(context), tracking: -.3),
    ],
  );
}
