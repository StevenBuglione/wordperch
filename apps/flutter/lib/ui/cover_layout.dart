import '../presets.dart';

/// The same jacket geometry drives real covers and the design fixtures.
extension CoverLayout on Display {
  double get homeWidth => couch
      ? (w * .1125).clamp(135.0, 216.0)
      : short
      ? (h * .2687).clamp(72.0, 108.0)
      : wide
      ? (h * .222).clamp(146.0, 255.0)
      : split
      ? 266
      : (w * .46).clamp(0.0, 192.0);
  double get homeGap => couch
      ? 14
      : short
      ? 4
      : wide
      ? 10
      : 13;
  double get homeTitle => couch
      ? 64
      : h <= 640
      ? 29
      : split
      ? 45
      : 34;
  double get detailHeight =>
      h *
      (short
          ? .4
          : wide
          ? .415
          : split
          ? .375
          : .322);
  double get detailTop =>
      top +
      (couch
          ? 34
          : short
          ? 18
          : wide
          ? 47
          : 64);
}
