import 'plain_letters.dart';

final _username = RegExp(r'^[A-Za-z0-9._-]{3,64}$');

bool validUsername(String name) => _username.hasMatch(name);

String suggestedUsername(String name) {
  final words = plainLetters(name.trim())
      .replaceAll(RegExp(r"['’]"), '')
      .replaceAll(RegExp('[^a-z0-9._-]+'), '.')
      .replaceAll(RegExp(r'\.{2,}'), '.');
  final short = words.length > 64 ? words.substring(0, 64) : words;
  final made = short.replaceAll(RegExp(r'^[._-]+|[._-]+$'), '');
  if (made.length >= 3) return made;
  return made.isEmpty ? 'reader' : '$made.reader';
}

bool longEnoughPassword(String password) => password.trim().runes.length >= 15;
