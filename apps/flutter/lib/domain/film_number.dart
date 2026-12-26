final _film = RegExp(r'\btt\d{5,10}\b');

String? filmNumber(String typed) {
  final text = typed.trim().toLowerCase();
  final said = _film.firstMatch(text)?[0];
  if (said != null) return said;
  return RegExp(r'^\d{7,10}$').hasMatch(text) ? 'tt$text' : null;
}

int? filmYear(String typed) {
  final year = int.tryParse(typed.trim());
  return year != null && year >= 1880 && year <= 2100 ? year : null;
}
