import 'package:flutter/foundation.dart';
import '../books.dart';
import '../presets.dart';
import 'destination.dart';

enum Branch {
  home('Home', Destination.home),
  library('Library', Destination.libraryPage),
  ask('Ask', Destination.sceneAsk),
  notes('Notebook', Destination.books);

  const Branch(this.label, this.root);
  final String label;
  final Destination root;
}

/// Identity is unique even when opening two consecutive books or series.
class Visit {
  Visit(this.target, this.id, {this.key, this.playing = false});
  final Destination target;
  final int id;
  final String? key;
  final bool playing;
  Scene? get scene => switch (target) {
    Destination.home => Scene.home,
    Destination.detail => Scene.details,
    Destination.focus => playing ? Scene.playing : Scene.reader,
    Destination.sceneAsk => Scene.ask,
    Destination.sceneChat => Scene.answer,
    Destination.books => Scene.notes,
    Destination.editor => Scene.blank,
    _ => null,
  };
  Branch? get chrome => switch (target) {
    Destination.home || Destination.fresh || Destination.mix => Branch.home,
    Destination.libraryPage => Branch.library,
    Destination.chats ||
    Destination.sceneAsk ||
    Destination.sceneChat => Branch.ask,
    Destination.books || Destination.editor => Branch.notes,
    _ => null,
  };
}

class AppNavigation extends ChangeNotifier {
  AppNavigation(this.data, {required this.report, this.onLeave});
  final Session data;
  final VoidCallback? onLeave;
  final ValueChanged<String> report;
  Branch _active = Branch.home;
  Branch get active => _active;
  final _stacks = <Branch, List<Visit>>{};
  List<Visit> _path(Branch b) =>
      _stacks.putIfAbsent(b, () => [Visit(b.root, data.book)]);
  List<Visit> stack(Branch b) =>
      List.unmodifiable(_stacks[b] ?? const <Visit>[]);
  Visit get current => _path(active).last;
  int _revision = 0;
  int get revision => _revision;
  bool get canPop => _path(active).length > 1 || active != Branch.home;
  final resets = {for (final branch in Branch.values) branch: ValueNotifier(0)};

  void _changed() {
    onLeave?.call();
    notifyListeners();
    report(current.scene?.name ?? current.target.name);
  }

  void select(Branch b) {
    final path = _path(b);
    if (b == active) {
      if (path.length == 1) {
        resets[b]!.value++;
      } else {
        path.removeRange(1, path.length);
      }
    }
    _active = b;
    _restore();
    _changed();
  }

  void _restore() {
    final v = current;
    if (v.target == Destination.detail ||
        readingRoutes.contains(v.target) && v.key == null) {
      data.choose(v.id);
    }
  }

  bool returnTo(Destination target) {
    final path = _path(active);
    final index = path.lastIndexWhere((v) => v.target == target);
    if (index < 0) return false;
    path.removeRange(index + 1, path.length);
    _restore();
    _changed();
    return true;
  }

  void back() {
    final path = _path(active);
    if (path.length > 1) {
      path.removeLast();
    } else if (active != Branch.home) {
      _active = Branch.home;
    } else {
      return;
    }
    _restore();
    _changed();
  }

  void open(Scene scene) {
    switch (scene) {
      case Scene.home:
        _active = Branch.home;
        select(Branch.home);
      case Scene.ask:
        go(Destination.sceneAsk);
      case Scene.notes:
        go(Destination.books);
      case Scene.blank:
        go(Destination.editor);
      case Scene.answer:
        go(Destination.sceneChat);
      case Scene.details:
        go(Destination.detail);
      case Scene.reader || Scene.playing:
        go(Destination.focus, playing: scene == Scene.playing);
    }
  }

  static const readingRoutes = {
    Destination.focus,
    Destination.page,
    Destination.along,
    Destination.listen,
    Destination.player,
    Destination.drive,
    Destination.wrist,
  };
  // Selecting a different mode replaces the current reader. One Back still returns to the book.
  void readerMode(Destination mode, {int? chapter, int? word}) {
    assert(readingRoutes.contains(mode));
    final path = _path(active);
    final index = path.lastIndexWhere(
      (v) => readingRoutes.contains(v.target) && v.key == null,
    );
    final id = index < 0 ? data.book : path[index].id;
    data.choose(id, chapter);
    data.begin();
    if (word != null) data.word = word;
    if (index >= 0) path.removeRange(index, path.length);
    path.add(Visit(mode, id));
    _changed();
  }

  void jump(int chapter, {int? word}) {
    final page = _path(active).lastWhere(
      (v) => readingRoutes.contains(v.target),
      orElse: () => Visit(Destination.page, data.book),
    );
    readerMode(page.target, chapter: chapter, word: word ?? 0);
  }

  void go(Destination target, {int? id, String? key, bool playing = false}) {
    if (target == Destination.bookMenu && id != null) data.choose(id);
    if (target == Destination.libraryPage) {
      select(Branch.library);
      return;
    }
    if (target == Destination.home) {
      select(Branch.home);
      return;
    }
    if (target == Destination.listen ||
        target == Destination.along ||
        target == Destination.player && key == null) {
      if (id != null) data.choose(id);
      data.begin();
    }
    if (target == Destination.detail ||
        target == Destination.page ||
        target == Destination.focus) {
      if (id != null) data.choose(id);
      if (target != Destination.detail) data.begin();
    }
    final path = _path(active);
    final visit = Visit(target, id ?? data.book, key: key, playing: playing);
    if (current.target == target &&
        current.id == visit.id &&
        current.key == key &&
        target != Destination.detail) {
      path.last = visit;
    } else {
      path.add(visit);
    }
    _changed();
  }

  void reset(Scene scene, {Destination? target, int id = 0}) {
    _revision++;
    data.quiz.sample(target ?? Destination.home);
    if (target == Destination.series && id == 0) id = 15;
    if (target == Destination.podcast && id == 0) id = 3;
    _stacks.clear();
    if (target == Destination.fresh) {
      data.reading.clear();
    } else {
      data.reading.resetSample();
    }
    _active = switch (scene) {
      Scene.ask || Scene.answer => Branch.ask,
      Scene.notes || Scene.blank => Branch.notes,
      _ => Branch.home,
    };
    if (target == Destination.libraryPage) _active = Branch.library;
    data.choose(id);
    data.prompt = question;
    data.answer = reply;
    if (scene == Scene.blank) data.draft();
    if (scene == Scene.notes) data.selected = data.original;
    if (scene == Scene.reader || scene == Scene.playing) {
      data.choose(0, 6);
      data.wpm = 350;
      data.word = 0;
    }
    final root = _path(active).first;
    if (target != null && target != root.target) {
      final reviewId = id != 0
          ? id
          : switch (target) {
              Destination.scenePassage || Destination.sceneEntry => 2,
              Destination.scenePerson || Destination.sceneLore => 1,
              _ => id,
            };
      go(target, id: reviewId);
    } else if (root.scene != scene && target == null) {
      open(scene);
    } else {
      _changed();
    }
  }

  @override
  void dispose() {
    for (final signal in resets.values) {
      signal.dispose();
    }
    super.dispose();
  }
}
