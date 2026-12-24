String coverTitle(String title) {
  if (title.length <= 36) return title;
  final stop = title.indexOf(RegExp('[:;,(]'), 4);
  return stop < 0 ? title : title.substring(0, stop).trimRight();
}
