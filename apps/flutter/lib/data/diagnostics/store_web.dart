import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:web/web.dart' as web;

import 'store.dart';

const mostKept = 64 * 1024;

class PlatformReports implements ReportStore {
  String _key(String owner) =>
      'wordperch.diagnostics.${sha256.convert(utf8.encode(owner))}';

  @override
  Future<String?> read(String owner) async =>
      web.window.localStorage.getItem(_key(owner));

  @override
  Future<void> write(String owner, String? saved) async {
    if (saved == null) {
      web.window.localStorage.removeItem(_key(owner));
    } else {
      web.window.localStorage.setItem(_key(owner), saved);
    }
  }
}
