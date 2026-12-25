final _written = RegExp(r'^[A-Z0-9]{8}$');

String? tvCodeIn(String text) {
  final plain = text.trim().toUpperCase().replaceAll(RegExp(r'[\s-]'), '');
  if (_written.hasMatch(plain)) return plain;
  final link = Uri.tryParse(text.trim());
  if (link == null || !link.isScheme('https') && !link.isScheme('http')) {
    return null;
  }
  final code = link.queryParameters['pair']?.toUpperCase() ?? '';
  return _written.hasMatch(code) ? code : null;
}
