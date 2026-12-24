import 'package:flutter/widgets.dart';

import '../domain/title_mark.dart';

class BookCloth {
  const BookCloth._(this.ground, this.foil);
  factory BookCloth.of(String title) => _all[titleMark(title, _all.length)];
  factory BookCloth.at(int mark) => _all[mark % _all.length];
  final Color ground, foil;

  static bool labelled(String title) =>
      labelledAt(titleMark(title, _all.length * 2));

  static bool labelledAt(int mark) => mark >= _all.length;

  static const kin = [0, 1, 2, 3, 4, 1, 2, 3, 3, 0];

  static const _all = [
    BookCloth._(Color(0xff23395b), Color(0xfff0dfb4)),
    BookCloth._(Color(0xff5e2435), Color(0xfff4dcc6)),
    BookCloth._(Color(0xff2c4a3b), Color(0xffece0bd)),
    BookCloth._(Color(0xff74451f), Color(0xfff8e8ca)),
    BookCloth._(Color(0xff3f3a63), Color(0xffe7dff4)),
    BookCloth._(Color(0xff86382b), Color(0xfffae4d3)),
    BookCloth._(Color(0xff1e4f58), Color(0xffdcf0e8)),
    BookCloth._(Color(0xff4b4238), Color(0xffeee3cd)),
    BookCloth._(Color(0xff5f511c), Color(0xfff7edc4)),
    BookCloth._(Color(0xff414a55), Color(0xffe8ecef)),
  ];

  LinearGradient get face => LinearGradient(
    begin: Alignment.topLeft,
    end: Alignment.bottomRight,
    colors: [
      Color.lerp(ground, const Color(0xffffffff), .09)!,
      ground,
      Color.lerp(ground, const Color(0xff000000), .16)!,
    ],
    stops: const [0, .45, 1],
  );

  LinearGradient get light => LinearGradient(
    begin: Alignment.topCenter,
    end: Alignment.bottomCenter,
    colors: [
      Color.lerp(ground, const Color(0xffffffff), .06)!,
      ground.withValues(alpha: .8),
      ground.withValues(alpha: 0),
    ],
    stops: const [0, .3, .68],
  );
}
