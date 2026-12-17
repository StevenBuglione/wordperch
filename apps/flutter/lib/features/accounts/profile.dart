import '../ask/conversations.dart';
import 'package:flutter/foundation.dart';
import '../../books.dart';
import '../reader/reading_controller.dart';
import '../library/home.dart';

enum Connector {
  chatGPT('ChatGPT', 'Sign-in with ChatGPT'),
  claude('Claude', 'Claude account'),
  antigravity('Antigravity', 'Google account'),
  openRouter('OpenRouter', 'Provider authorization'),
  copilot('GitHub Copilot', 'Device code');

  const Connector(this.label, this.method);
  final String label, method;
}

enum LinkState { disconnected, linked, removalPending }

enum ReaderRole { administrator, reader }

/// Sample identities own independent reading lists, draft buffers and options.
/// These are preview states only. No secrets or connection tokens belong here.
class Profile extends ChangeNotifier {
  Profile(this.name, this.role);
  final String name;
  final ReaderRole role;
  bool get admin => role == ReaderRole.administrator;
  final library = Session();
  final chats = Conversations();
  final reader = ReaderPreferences();
  final shelves = ShelfPreferences();
  final _picks = <String, int>{};
  final _flags = <String>{};
  final _fields = <String, String>{'Library name': 'Home library'};
  String value(String id) => _fields[id] ?? '';
  int pick(String key) => _picks[key] ?? 0;
  bool on(String key) => _flags.contains(key);
  void enter(String key, String value) {
    _fields[key] = value;
    notifyListeners();
  }

  void toggle(String key) {
    if (!_flags.remove(key)) _flags.add(key);
    notifyListeners();
  }

  void choose(String key, int value) {
    _picks[key] = value;
    notifyListeners();
  }

  Connector get connector => Connector.values[pick('provider')];
  final _connections = {Connector.chatGPT: LinkState.linked};
  LinkState state(Connector item) =>
      _connections[item] ?? LinkState.disconnected;
  Iterable<String> get linked => Connector.values
      .where((item) => state(item) == LinkState.linked)
      .map((i) => i.label);
  void connect() {
    if (state(connector) == LinkState.disconnected) {
      _setConnection(LinkState.linked);
    }
  }

  void disconnect() {
    if (state(connector) == LinkState.linked) {
      _setConnection(LinkState.removalPending);
    }
  }

  void confirmRemoval() {
    if (state(connector) == LinkState.removalPending) {
      _setConnection(LinkState.disconnected);
    }
  }

  void _setConnection(LinkState value) {
    _connections[connector] = value;
    notifyListeners();
  }

  @override
  void dispose() {
    chats.dispose();
    library.dispose();
    reader.dispose();
    shelves.dispose();
    super.dispose();
  }
}

class Household extends ChangeNotifier {
  final members = [
    Profile('Alex', ReaderRole.administrator),
    Profile('Robin', ReaderRole.reader),
  ];
  late Profile active = members.first;
  void switchTo(Profile next) {
    if (!members.contains(next) || active == next) return;
    active = next;
    notifyListeners();
  }

  @override
  void dispose() {
    for (final profile in members) {
      profile.dispose();
    }
    super.dispose();
  }
}
