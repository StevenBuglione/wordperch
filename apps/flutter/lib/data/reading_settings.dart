import 'dart:async';

import '../domain/home_rows.dart';
import '../domain/home_shape.dart';
import '../domain/personalization.dart';
import '../domain/reading_pace.dart';
import 'device_storage.dart';
import 'native_settings.dart'
    if (dart.library.js_interop) 'web_settings.dart'
    as host;

typedef SettingMap = Map<String, String>;
typedef Changes = Map<String, String?>;

enum ReadingWay {
  focus('focus', 'Focus'),
  listen('listen', 'Listen'),
  page('read', 'Page');

  const ReadingWay(this.key, this.label);
  final String key, label;
  static ReadingWay? parse(String? key) =>
      values.where((v) => v.key == key).firstOrNull;
}

enum PageTurn {
  slide,
  curl,
  fade,
  scroll;

  static PageTurn parse(String? layout, String? turn) => layout != 'pages'
      ? scroll
      : values.where((v) => v != scroll && v.name == turn).firstOrNull ?? slide;
}

enum Appearance {
  dark('DARK', 'Dark'),
  paper('PAPER', 'Paper'),
  contrast('CONTRAST', 'High contrast');

  const Appearance(this.key, this.label);
  final String key, label;
}

class ReadingSettings {
  ReadingSettings._(
    this.book,
    this._values,
    this._save,
    this.available,
    this._series,
    this._wayKey,
  );
  final String? _series, _wayKey;
  final String? book;
  final SettingMap _values;
  final Future<void> Function(Changes) _save;
  bool available;
  static const page = {
    'theme',
    'textScale',
    'font',
    'spacing',
    'paragraphs',
    'indent',
    'hyphens',
    'margins',
    'layout',
    'turn',
    'columns',
    'justify',
    'dropCaps',
    'letters',
    'words',
  };
  static const focus = {
    'focusWpm',
    'focusTop',
    'focusWords',
    'focusPause',
    'focusFont',
    'focusVoice',
  };
  static Future<void>? _pending;
  static Future<ReadingSettings> open(
    String? book, {
    String? series,
    String? reader,
    Future<SettingMap> Function(List<String>) read = host.read,
    Future<void> Function(Changes) write = host.write,
  }) async {
    if (DeviceStorage.ephemeral case final storage?) {
      read = storage.read;
      write = storage.write;
    }
    final wayKey = reader != null && book != null
        ? 'reader.mode.$reader.$book'
        : null;
    await _pending;
    try {
      return ReadingSettings._(
        book,
        await read([
          if (book == null) ...['welcomed', 'ui.language', 'serverName'],
          for (final name in accessibility) 'a11y.$name',
          'mode',
          if (book == null) ...['home.rows', 'home.shape', Personalization.key],
          'reader.way',
          'reader.wpm',
          'reader.focusTried',
          ?wayKey,
          'listen.voice',
          'listen.rate',
          'music.volume',
          'reader.translateTo',
          if (book != null) ...['reader.pdfView.$book', 'reader.pages@$book'],
          if (series != null) ...[
            'comic.layout@$series',
            'comic.direction@$series',
          ],
          for (final k in {...page, ...focus}) 'reader.$k',
          if (book != null)
            for (final k in page) 'reader.$k@$book',
        ]),
        write,
        true,
        series,
        wayKey,
      );
    } on Object catch (_) {
      return ReadingSettings._(book, {}, write, false, series, wayKey);
    }
  }

  static const accessibility = {
    'solid',
    'motion',
    'bold',
    'detail',
    'ring',
    'follow',
  };
  bool enabled(String name) => switch (name) {
    'ring' => _values['a11y.ring'] == 'bold',
    'detail' => _values['a11y.detail'] == 'full',
    'follow' => _values['a11y.follow'] != 'off',
    _ => _values['a11y.$name'] == 'on',
  };
  void toggle(String name, bool on) {
    if (!accessibility.contains(name)) throw ArgumentError.value(name);
    final choice = switch (name) {
      'ring' => on ? 'bold' : 'standard',
      'detail' => on ? 'full' : 'brief',
      _ => on ? 'on' : 'off',
    };
    _apply({'a11y.$name': choice});
  }

  String get serverName => _values['serverName'] ?? 'Home Library';
  void rememberServerName(String name) => _apply({'serverName': name});
  String get language => _values['ui.language'] ?? 'device';
  void setLanguage(String value) =>
      _apply({'ui.language': value == 'device' ? null : value});

  Personalization get chrome =>
      Personalization.read(_values[Personalization.key]);
  void setChrome(Personalization value) =>
      _apply({Personalization.key: value.stored});

  HomeRows get homeRows => HomeRows.read(_values['home.rows']);
  void setHomeRows(HomeRows rows) => _apply({'home.rows': rows.stored});
  HomeShape? get homeShape => HomeShape.read(_values['home.shape']);
  void rememberHome(HomeShape? shape) {
    if (_values['home.shape'] != shape?.stored) {
      _apply({'home.shape': shape?.stored});
    }
  }

  bool get rearranged =>
      homeRows.rearranged || chrome.rearranged || way != ReadingWay.page;
  void useUsualLayout() => _apply({
    'home.rows': null,
    Personalization.key: chrome.usual.stored,
    'reader.way': null,
  });
  ReadingPace get pace => ReadingPace.from(_values['reader.wpm']);
  void setPace(int value) {
    if (ReadingPace.choices.contains(value)) _apply({'reader.wpm': '$value'});
  }

  bool get welcomed => _values.containsKey('welcomed');
  void welcome() => _apply({'welcomed': '1'});
  bool get focusTried => _values.containsKey('reader.focusTried');
  void tryFocus() => _apply({'reader.focusTried': '1'});
  Appearance get appearance =>
      Appearance.values.where((m) => m.key == _values['mode']).firstOrNull ??
      Appearance.dark;
  void chooseAppearance(Appearance value) => _apply({'mode': value.key});
  ReadingWay get way =>
      ReadingWay.parse(_values[_wayKey]) ??
      ReadingWay.parse(_values['reader.way']) ??
      ReadingWay.page;
  void chooseWay(ReadingWay way) {
    if (book != null && _wayKey == null) return;
    _apply({_wayKey ?? 'reader.way': way.key});
  }

  String? get voice => _values['listen.voice'];
  double? get rate => double.tryParse(_values['listen.rate'] ?? '');
  void setVoice(String? voice) => _apply({'listen.voice': voice});
  void setRate(double rate) => _apply({'listen.rate': rate.toStringAsFixed(1)});
  double? get musicVolume => double.tryParse(_values['music.volume'] ?? '');
  void setMusicVolume(double volume) =>
      _apply({'music.volume': volume.clamp(0, 1).toStringAsFixed(2)});
  String? get translateTo => _values['reader.translateTo'];
  void setTranslateTo(String code) => _apply({'reader.translateTo': code});
  String? get pageCounts => _values['reader.pages@$book'];
  set pageCounts(String? value) {
    if (book != null) _apply({'reader.pages@$book': value});
  }

  bool get original => _values['reader.pdfView.$book'] == 'original';
  void setOriginal(bool on) =>
      _apply({'reader.pdfView.$book': on ? 'original' : 'text'});
  bool rightToLeft(bool fallback) =>
      switch (_values['comic.direction@$_series']) {
        'rtl' => true,
        'ltr' => false,
        _ => fallback,
      };
  void setDirection(bool rtl) =>
      _apply({'comic.direction@$_series': rtl ? 'rtl' : 'ltr'});
  String comicLayout(bool wide) {
    final mode = _values['comic.layout@$_series'];
    return const {'single', 'two', 'scroll'}.contains(mode)
        ? mode!
        : wide
        ? 'two'
        : 'single';
  }

  void setComicLayout(String name) => _apply({'comic.layout@$_series': name});
  String key(String k) {
    if (!page.contains(k) && !focus.contains(k)) throw ArgumentError.value(k);
    return page.contains(k) && book != null ? 'reader.$k@$book' : 'reader.$k';
  }

  String? get(String k) => _values[key(k)] ?? _values['reader.$k'];
  bool get customized =>
      book != null && page.any((k) => _values.containsKey(key(k)));
  void set(String k, String v) {
    final cap = int.tryParse(v);
    _apply({
      key(k): v,
      if (k == 'focusTop' &&
          cap != null &&
          phoneLimits.contains(cap) &&
          _number('focusWpm', 150, 1200, 350) > cap)
        'reader.focusWpm': v,
    });
  }

  void reset({bool promote = false}) {
    if (!customized) return;
    final changes = <String, String?>{};
    for (final k in page) {
      final own = _values[key(k)];
      if (own == null) continue;
      if (promote) changes['reader.$k'] = own;
      changes[key(k)] = null;
    }
    _apply(changes);
  }

  void _apply(Changes delta) {
    for (final entry in delta.entries) {
      final v = entry.value;
      if (v == null) {
        _values.remove(entry.key);
      } else {
        _values[entry.key] = v;
      }
    }
    if (available) {
      final task = (_pending ?? Future<void>.value())
          .then((_) => _save(delta))
          .catchError((Object _) {
            available = false;
          });
      _pending = task;
      unawaited(
        task.whenComplete(() {
          if (identical(_pending, task)) _pending = null;
        }),
      );
    }
  }

  Future<void> flush() async => await _pending;
  int _number(String k, int low, int high, int fallback) {
    final n = int.tryParse(get(k) ?? '');
    return n != null && n >= low && n <= high ? n : fallback;
  }

  static const focusSpeeds = [250, 300, 350, 400, 500, 600];
  static const phoneLimits = [...focusSpeeds, 900, 1200];
  int get phoneTop => focusVoice ? top : phoneLimit;
  int get phoneLimit {
    final cap = int.tryParse(get('focusTop') ?? '');
    return phoneLimits.contains(cap) ? cap! : phoneLimits.last;
  }

  int get phoneSpeed =>
      _number('focusWpm', 150, 1200, 350).clamp(150, phoneTop);
  int get top {
    final cap = int.tryParse(get('focusTop') ?? '');
    return focusSpeeds.contains(cap) ? cap! : focusSpeeds.last;
  }

  List<int> get speeds => focusSpeeds.where((v) => v <= top).toList();
  int get speedIndex =>
      speeds.indexWhere((v) => v >= speed).clamp(0, speeds.length - 1);
  double? get paragraphGap => switch (get('paragraphs')) {
    'none' => 0,
    'small' => .4,
    'large' => 1.4,
    _ => _optionalDecimal('paragraphs', 0, 3),
  };
  double get indent => switch (get('indent')) {
    'small' => 1,
    'medium' => 1.5,
    'large' => 2.5,
    _ => _decimal('indent', 0, 4, 0),
  };
  double get letters => switch (get('letters')) {
    'tight' => -.02,
    'loose' => .03,
    'looser' => .06,
    _ => _decimal('letters', -.05, .2, 0),
  };
  double get wordSpace => switch (get('words')) {
    'wide' => .1,
    'wider' => .25,
    _ => _decimal('words', -.1, .6, 0),
  };

  int get speed => _number('focusWpm', 150, 1200, 350).clamp(150, top);
  int get words => _number('focusWords', 1, 3, 1);
  bool get linger => get('focusPause') != 'off';
  bool get serif => get('font') != 'inter';
  bool get focusVoice => get('focusVoice') == 'on';
  bool get focusSerif => get('focusFont') == 'serif';
  bool get dropCaps => get('dropCaps') != 'off';
  bool get hyphens => get('hyphens') == 'on';
  bool get justify => get('justify') == 'on';
  double _decimal(String k, double low, double high, double fallback) =>
      _optionalDecimal(k, low, high) ?? fallback;
  double? _optionalDecimal(String k, double low, double high) {
    final n = double.tryParse(get(k) ?? '');
    return n != null && n >= low && n <= high ? n : null;
  }

  PageTurn get turn => PageTurn.parse(get('layout'), get('turn'));
  bool get paged => turn != PageTurn.scroll;
  void chooseTurn(PageTurn choice) {
    set('layout', choice == PageTurn.scroll ? 'scroll' : 'pages');
    if (choice != PageTurn.scroll) set('turn', choice.name);
  }

  int get columns => _number('columns', 1, 2, 2);
  double get tvMeasure {
    final margins = get('margins');
    final n = double.tryParse(margins ?? '');
    return switch (margins) {
      'narrow' => 1500,
      'wide' => 1040,
      _ =>
        n != null && n.isFinite ? (1600 - 7 * n).clamp(1000.0, 1500.0) : 1280,
    };
  }

  double measure(bool phone) => switch (get('margins')) {
    'wide' => 520,
    'narrow' => 760,
    final value when double.tryParse(value ?? '')?.isFinite == true =>
      (800 - 4 * inset(40)).clamp(480.0, 760.0),
    _ => phone ? 680 : 650,
  };
  double pageMargin(bool phone) => switch (get('margins')) {
    'wide' => phone ? 56 : 72,
    'narrow' => 24,
    _ => inset(40),
  };
  double get scale => _decimal('textScale', .5, 2, 1);
  double get spacing => switch (get('spacing')) {
    'compact' => .88,
    'relaxed' => 1.14,
    'airy' => 1.30,
    _ => _decimal('spacing', .8, 1.8, 1),
  };
  double inset(double normal) => switch (get('margins')) {
    'narrow' => normal * .56,
    'wide' => normal * 1.65,
    _ => _decimal('margins', 8, 120, normal),
  };
}
