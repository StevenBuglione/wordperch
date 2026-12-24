import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/catalog.dart';
import '../data/offline/downloads.dart';
import '../data/offline/saved_copy.dart';

enum KeepNotice { removed, unsent, scan, failed, full }

class BookKeep extends ChangeNotifier {
  BookKeep(this.downloads, this.book) {
    unawaited(look());
  }
  final Downloads downloads;
  final CatalogBook book;
  SavedEntry? saved;
  double? progress;
  KeepNotice? notice;
  bool known = false, _closed = false;

  bool get offered => known && (downloads.allowed || saved != null);

  Future<void> look() async {
    final List<SavedEntry> entries;
    try {
      entries = await downloads.books.list();
    } on Object catch (_) {
      return;
    }
    saved = entries
        .where((entry) => entry.id == book.id && !entry.automatic)
        .firstOrNull;
    known = true;
    _tell();
  }

  Future<void> change(bool keep, double pixels) async {
    if (progress != null) return;
    progress = 0;
    notice = null;
    _tell();
    try {
      if (keep) {
        await downloads.save(book, pixels, (value) {
          progress = value;
          _tell();
        });
      } else {
        notice = await downloads.books.remove(book.id) == 0
            ? KeepNotice.removed
            : KeepNotice.unsent;
      }
    } on ApiFailure catch (e) {
      notice = switch (e.code) {
        'scan' => KeepNotice.scan,
        'saved_change' => KeepNotice.unsent,
        _ => KeepNotice.failed,
      };
    } on Object catch (_) {
      notice = KeepNotice.full;
    }
    progress = null;
    await look();
    _tell();
  }

  void _tell() {
    if (!_closed) notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    super.dispose();
  }
}
