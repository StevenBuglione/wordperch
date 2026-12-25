import 'dart:io';

import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/domain/app_lock.dart';

import '../queue_fixture.dart';

RegExp _rule(String path, String line) => RegExp(
  RegExp(line)
      .firstMatch(File(path).readAsStringSync())![1]!
      .replaceAll(r'\\', r'\')
      .replaceFirst('^wordperch[.]', '^'),
);

class PhoneStore extends MemoryStore {
  PhoneStore(this.keeps, this.warns, this.erases);
  final RegExp keeps, warns, erases;

  static const _swift = 'ios/Runner', _kotlin = 'android/app/src/main';
  static final kinds = {
    'iPhone': () => PhoneStore(
      _rule('$_swift/AppDelegate.swift', r'func displayKey[^"]*"([^"]+)"'),
      _rule('$_swift/LockBridge.swift', r'let unsent = "([^"]+)"'),
      _rule('$_swift/LockBridge.swift', r'let personal = "([^"]+)"'),
    ),
    'Android': () => PhoneStore(
      _rule(
        '$_kotlin/java/com/wordperch/app/MainActivity.java',
        r'boolean displayKey[^"]*"([^"]+)"',
      ),
      _rule(
        '$_kotlin/kotlin/com/wordperch/app/LockBridge.kt',
        r'val UNSENT = Regex\("([^"]+)"',
      ),
      _rule(
        '$_kotlin/kotlin/com/wordperch/app/LockBridge.kt',
        r'val PERSONAL = Regex\("([^"]+)"',
      ),
    ),
  };

  @override
  Future<void> access(List<String> wanted, Mutation change) {
    if (!wanted.every(keeps.hasMatch)) throw const StorageFailure();
    return super.access(wanted, change);
  }

  UnsentWork get warned => UnsentWork.count({
    for (final MapEntry(:key, :value) in data.entries)
      if (value != null && warns.stringMatch(key) == key) key: value,
  });

  Iterable<String> get left => data.entries
      .where((kept) => kept.value != null && !erases.hasMatch(kept.key))
      .map((kept) => kept.key);
}
