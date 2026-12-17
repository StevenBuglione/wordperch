import '../presets.dart';

extension BrowseLayout on Display {
  int get columns => couch || w >= 1300
      ? 7
      : short || wide
      ? 6
      : w >= 520
      ? 4
      : 3;
  double get spacing => couch
      ? 33
      : split
      ? 24
      : 14;
  double get gutter => couch
      ? 108
      : short
      ? 70
      : split
      ? 64
      : 20;
  // Home and Library include the hardware inset in their shelf margins.
  // The Search page follows the detail header inset instead.
  double get shelfInset =>
      side +
      (couch
          ? 20
          : wide
          ? (w < 1200 ? 38 : 64)
          : split
          ? 44
          : short
          ? 8
          : 20);
  double get shelfGap => couch
      ? 30
      : split
      ? 24
      : 16;
  double get printedWidth => couch
      ? 178
      : wide
      ? (h > 850 ? 161 : 137)
      : split
      ? 144
      : 112;
  int get posterColumns => couch
      ? 5
      : wide
      ? 7
      : short || split
      ? 5
      : w < 600
      ? 3
      : 4;
  double get posterGap => couch
      ? 26
      : w < 600
      ? 11
      : 16;
  double get titleSize => couch
      ? 58
      : short
      ? 28
      : 36;
  double get meta => couch
      ? 27
      : split
      ? 18
      : 15;
  double get sectionSize => couch
      ? 38
      : split
      ? 28
      : 23;
}
