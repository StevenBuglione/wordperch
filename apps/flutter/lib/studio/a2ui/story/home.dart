import 'dart:ui' as ui;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../../domain/story_book.dart';
import '../../../ui/book_cloth.dart';
import '../../../ui/cover_colors.dart';
import '../../../ui/story/bits.dart';
import '../../../ui/story/look.dart';
import '../../../ui/tokens.dart';
import '../../../ui/tones.dart';
import '../../../ui/typography.dart';
import 'stage.dart';

class StoryCover {
  StoryCover(this.colors, this.image);
  final CoverColors colors;
  final ui.Image? image;

  static Future<StoryCover> load(StoryData data) async {
    final path = data['cover'];
    if (path is String) {
      final bytes = await rootBundle.load(path);
      final codec = await ui.instantiateImageCodec(bytes.buffer.asUint8List());
      final image = (await codec.getNextFrame()).image;
      codec.dispose();
      final colors = await CoverColors.resolve(image, image);
      if (colors != null) return StoryCover(colors, image);
    }
    final cloth = BookCloth.of(StoryBook.of(data['book']).title);
    return StoryCover(
      CoverColors(
        HSLColor.fromColor(cloth.ground),
        HSLColor.fromColor(cloth.foil),
      ),
      null,
    );
  }
}

class StoryHome extends StatelessWidget {
  const StoryHome(this.data, this.cover, this.card, {super.key});
  final StoryData data;
  final StoryCover cover;
  final Widget card;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context), book = StoryBook.of(data['book']);
    final safe = MediaQuery.paddingOf(context);
    return ColoredBox(
      color: look.tones.canvas,
      child: ListView(
        padding: EdgeInsets.fromLTRB(20, safe.top + 14, 20, safe.bottom + 20),
        children: [
          Text(
            'Home',
            style: type(
              34,
              weight: FontWeight.w700,
              color: look.ink,
              tracking: -.95,
              height: 1.15,
              optical: true,
            ),
          ),
          const SizedBox(height: 22),
          Center(child: StoryJacket(cover, book.title, '${data['author']}')),
          const SizedBox(height: 20),
          _line(book.title, 21, look.ink, FontWeight.w700),
          const SizedBox(height: 4),
          _line(
            '${look.words.chapter(book.place)} · ${data['progress']}',
            15,
            look.quiet,
            FontWeight.w400,
          ),
          const SizedBox(height: 18),
          Center(
            child: SizedBox(
              width: 170,
              child: StoryPill('Resume', () {}, icon: Icons.menu_book),
            ),
          ),
          const SizedBox(height: 26),
          DecoratedBox(
            decoration: BoxDecoration(
              color: look.card,
              borderRadius: BorderRadius.circular(UiCorner.group),
            ),
            child: card,
          ),
        ],
      ),
    );
  }

  Widget _line(String words, double size, Color color, FontWeight weight) =>
      Text(
        words,
        textAlign: TextAlign.center,
        style: type(size, color: color, weight: weight, tracking: -.3),
      );
}

class StoryJacket extends StatelessWidget {
  const StoryJacket(
    this.cover,
    this.title,
    this.author, {
    this.wide = 176,
    super.key,
  });
  final StoryCover cover;
  final String title, author;
  final double wide;

  @override
  Widget build(BuildContext context) {
    final cloth = BookCloth.of(title);
    return DecoratedBox(
      decoration: BoxDecoration(
        gradient: cloth.face,
        borderRadius: BorderRadius.circular(7),
        boxShadow: const [
          BoxShadow(
            color: Color(0x59000000),
            blurRadius: 26,
            offset: Offset(0, 12),
          ),
        ],
      ),
      child: ClipRRect(
        borderRadius: BorderRadius.circular(7),
        child: SizedBox(width: wide, height: wide * 1.49, child: _face(cloth)),
      ),
    );
  }

  Widget _face(BookCloth cloth) => cover.image != null
      ? RawImage(image: cover.image, fit: BoxFit.cover)
      : MediaQuery.withNoTextScaling(
          child: Padding(
            padding: EdgeInsets.fromLTRB(
              wide * .1,
              wide * .14,
              wide * .08,
              wide * .11,
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  title,
                  style: type(
                    wide * .142,
                    book: true,
                    optical: true,
                    weight: FontWeight.w500,
                    color: cloth.foil,
                    height: 1.1,
                  ),
                ),
                const Spacer(),
                Text(author, style: type(wide * .074, color: cloth.foil)),
              ],
            ),
          ),
        );
}

class StoryRoom extends StatelessWidget {
  const StoryRoom({
    required this.cover,
    required this.tones,
    required this.child,
    this.data = const {},
    super.key,
  });
  final StoryCover cover;
  final Tones tones;
  final Widget child;
  final StoryData data;

  @override
  Widget build(BuildContext context) => ToneScope(
    tones,
    child: StoryLook(
      colors: cover.colors,
      tones: tones,
      jacket: StoryJacket(
        cover,
        StoryBook.of(data['book']).title,
        '${data['author'] ?? ''}',
        wide: 104,
      ),
      child: Material(type: MaterialType.transparency, child: child),
    ),
  );
}
