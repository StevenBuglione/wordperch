const mostPicturePixels = 120 * 1000 * 1000;

bool pictureTooLarge(int width, int height) =>
    width * height > mostPicturePixels;

bool pictureWasLost(List<int> drawn, List<int> seen) =>
    _empty(drawn) || _black(drawn) && !_black(seen);

bool _empty(List<int> rgba) {
  for (var at = 3; at < rgba.length; at += 4) {
    if (rgba[at] != 0) return false;
  }
  return true;
}

bool _black(List<int> rgba) {
  for (var at = 0; at < rgba.length; at++) {
    if (at % 4 != 3 && rgba[at] > 2) return false;
  }
  return true;
}
