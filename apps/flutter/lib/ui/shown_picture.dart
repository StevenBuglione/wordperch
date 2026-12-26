import 'dart:math' as math;
import 'dart:typed_data';

import 'package:flutter/painting.dart';

const mostShownPixels = 8 * 1024 * 1024;

ImageProvider shownPicture(Uint8List bytes, Size pixels, {double scale = 1}) {
  final width = math.max(1.0, pixels.width),
      height = math.max(1.0, pixels.height);
  final share = math.min(1.0, math.sqrt(mostShownPixels / (width * height)));
  return ResizeImage(
    MemoryImage(bytes, scale: scale),
    width: math.max(1, (width * share).floor()),
    height: math.max(1, (height * share).floor()),
    policy: ResizeImagePolicy.fit,
  );
}
