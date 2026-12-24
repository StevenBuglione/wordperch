int titleMark(String title, int kinds) {
  var mark = 7;
  for (final unit in title.trim().toLowerCase().codeUnits) {
    mark = (mark * 37 + unit) & 0x7fffffff;
  }
  return (mark ^ mark >> 15) % kinds;
}
