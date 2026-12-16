import '../data/api.dart';
import '../data/discovery.dart' show items;

typedef ModelId = ({String account, String? model});

ModelId modelId(Json choice) =>
    (account: choice['account'] as String, model: choice['model'] as String?);
Json choice(ModelId id) => {'account': id.account, 'model': ?id.model};

class ModelAccount {
  ModelAccount(Json data)
    : id = data['id'] as String,
      label = data['label'] as String,
      provider = data['provider'] as String? ?? '',
      monogram = data['monogram'] as String? ?? '',
      account = data['account'] as String?,
      cost = data['costLine'] as String,
      privacy = data['privacyLine'] as String,
      free = data['free'] == true {
    models = items(data, 'models').map((m) => Model(this, m)).toList();
  }
  final String id, label, provider, monogram, cost, privacy;
  final String? account;
  final bool free;
  late final List<Model> models;
}

class Model {
  Model(this.owner, Json data)
    : id = (account: owner.id, model: data['id'] as String),
      label = data['label'] as String,
      hint = data['hint'] as String?,
      description = data['description'] as String?,
      section = data['section'] as String?,
      context = data['context'] as int?,
      price = data['price'] as String?,
      free = data['free'] == true,
      reasoning = data['reasoning'] == true,
      tools = data['tools'] == true,
      vision = data['vision'] == true;
  final ModelAccount owner;
  final ModelId id;
  final String label;
  final String? hint, description, section, price;
  final int? context;
  final bool free, reasoning, tools, vision;
  String get chip => owner.free ? owner.label : '${owner.label} · $label';
  bool get enabled => hint == null;
  bool matches(List<String> query) {
    final fields = [
      label,
      id.model!,
      owner.label,
      ?description,
    ].map((s) => s.toLowerCase()).toList();
    return query.every((word) => fields.any((s) => s.contains(word)));
  }
}

sealed class MenuLine {
  const MenuLine();
}

class AccountLine extends MenuLine {
  const AccountLine(this.account);
  final ModelAccount account;
}

class HeadingLine extends MenuLine {
  const HeadingLine(this.title, [this.note]);
  final String title;
  final String? note;
}

class PickLine extends MenuLine {
  const PickLine(this.model, {this.named = false});
  final Model model;
  final bool named;
}

class MoreLine extends MenuLine {
  const MoreLine(this.key, this.count);
  final String key;
  final int count;
}

/// Matches ModelMenu.kt. Favorites preserve server order and are shared by
/// devices. Search uses all words, with selectable matches first.
class ChatModels {
  ChatModels(Json data)
    : accounts = items(data, 'accounts').map(ModelAccount.new).toList(),
      favorites = items(data, 'favorites').map(modelId).toList(),
      recent = items(data, 'recent').map(modelId).toList(),
      defaults = {
        for (final item in (data['defaults'] as Json? ?? {}).entries)
          item.key: modelId(item.value as Json),
      };
  final List<ModelAccount> accounts;
  final List<ModelId> favorites, recent;
  final Map<String, ModelId> defaults;
  Model? resolve(ModelId? id, {bool exact = false}) {
    final found = accounts.where((a) => a.id == id?.account).firstOrNull;
    final account =
        found ?? (id == null && !exact ? accounts.firstOrNull : null);
    if (account == null) return null;
    return account.models.where((m) => m.id == id).firstOrNull ??
        (exact && id?.model != null ? null : account.models.firstOrNull);
  }

  Model? forThread(Json? thread, {String mode = 'ask'}) {
    final selected = thread?['choice'] as Json?;
    final id = selected == null
        ? defaults[thread?['mode'] ?? mode]
        : modelId(selected);
    // A disconnected choice must not reroute a message to a different account.
    return resolve(id, exact: id != null);
  }

  List<ModelId> toggle(ModelId choice) {
    final copy = [...favorites];
    if (!copy.remove(choice)) copy.add(choice);
    return copy.length > 24 ? copy.sublist(copy.length - 24) : copy;
  }

  List<MenuLine> lines(ModelId? current, String query, Set<String> open) {
    final words = query
        .toLowerCase()
        .trim()
        .split(RegExp(r'\s+'))
        .where((s) => s.isNotEmpty)
        .toList();
    final lines = <MenuLine>[];
    if (words.isNotEmpty) {
      for (final account in accounts) {
        final found = account.models.where((m) => m.matches(words)).toList();
        if (found.isEmpty) continue;
        lines.add(AccountLine(account));
        final ordered = [
          ...found.where((m) => m.enabled),
          ...found.where((m) => !m.enabled),
        ];
        lines.addAll(ordered.take(60).map(PickLine.new));
      }
      return lines;
    }
    void group(String title, Iterable<ModelId> values, int max) {
      final available = values
          .map((v) => resolve(v, exact: true))
          .whereType<Model>()
          .take(max);
      if (available.isEmpty) return;
      lines.add(HeadingLine(title));
      lines.addAll(available.map((m) => PickLine(m, named: true)));
    }

    group('Favorites', favorites, 24);
    group('Recent', recent.where((r) => !favorites.contains(r)), 3);
    for (final account in accounts) {
      lines.add(AccountLine(account));
      final groups = <String?, List<Model>>{};
      for (final m in account.models) {
        (groups[m.section] ??= []).add(m);
      }
      for (final entry in groups.entries) {
        final key = "${account.id}/${entry.key ?? 'all'}";
        final list = entry.value;
        if (entry.key == 'paid' || entry.key != null && groups.length > 1) {
          final hints = list.map((m) => m.hint).toSet();
          lines.add(
            HeadingLine(
              entry.key == 'paid' ? 'Paid models' : 'Free models',
              hints.length == 1 ? hints.first : null,
            ),
          );
        }
        final blocked = list.length > 1 && list.every((m) => !m.enabled);
        final shown = list
            .take(
              open.contains(key)
                  ? list.length
                  : blocked
                  ? 0
                  : 6,
            )
            .toList();
        final selected = list.where((m) => m.id == current).firstOrNull;
        if (selected != null && !shown.contains(selected)) shown.add(selected);
        lines.addAll(shown.map(PickLine.new));
        if (shown.length < list.length) lines.add(MoreLine(key, list.length));
      }
    }
    return lines;
  }
}
