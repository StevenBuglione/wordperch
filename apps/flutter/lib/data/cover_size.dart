import 'dart:typed_data';

typedef SizedCover = ({Uint8List? bytes, CoverSize size});

enum CoverSize {
  small(240),
  medium(540),
  whole(null);

  const CoverSize(this.width);
  final int? width;

  static const tint = 120;
  static const full = 1 << 16;

  String? get asked => this == whole ? null : name;

  static CoverSize atLeast(int pixels) =>
      values.firstWhere((size) => size.width == null || size.width! >= pixels);

  static CoverSize given(CoverSize asked, String? tag) =>
      tag != null && tag.endsWith('-${asked.name}"') ? asked : whole;
}
