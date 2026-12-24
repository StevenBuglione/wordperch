bool sameItems<T>(List<T> one, List<T> two) {
  if (identical(one, two)) return true;
  if (one.length != two.length) return false;
  for (var i = 0; i < one.length; i++) {
    if (one[i] != two[i]) return false;
  }
  return true;
}
