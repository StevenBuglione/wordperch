import '../data/api/models.g.dart' as wire;
import 'wire_values.dart';

typedef ModelId = ({String account, String? model});

ModelId modelId(Json choice) =>
    (account: choice['account'] as String, model: choice['model'] as String?);
Json choice(ModelId id) => {'account': id.account, 'model': ?id.model};
ModelId _id(wire.AiModelChoice choice) =>
    (account: choice.account, model: choice.model);

class ModelAccount {
  ModelAccount(wire.AiModelAccount data)
    : id = data.id,
      label = data.label,
      provider = data.provider,
      monogram = data.monogram,
      account = data.account,
      cost = data.costLine,
      privacy = data.privacyLine,
      free = data.free,
      byUse = data.byUse {
    models = [...?data.models?.map((m) => Model(this, m))];
  }
  final String id, label, provider, monogram, cost, privacy;
  final String? account;
  final bool free, byUse;
  late final List<Model> models;
}

class Model {
  Model(this.owner, wire.AiModel data)
    : id = (account: owner.id, model: data.id),
      label = data.label,
      hint = data.hint,
      description = data.description,
      section = data.section,
      context = data.context,
      price = data.price,
      free = data.free,
      reasoning = data.reasoning,
      tools = data.tools,
      vision = data.vision;
  final ModelAccount owner;
  final ModelId id;
  final String label;
  final String? hint, description, section, price;
  final int? context;
  final bool free, reasoning, tools, vision;
  String get chip => owner.free ? owner.label : '${owner.label} · $label';
  bool get enabled => hint == null;
  bool get costs => owner.byUse && !free;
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

enum ModelHeading { favorites, recent, paid, free }

class HeadingLine extends MenuLine {
  const HeadingLine(this.heading, [this.note]);
  final ModelHeading heading;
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

class ChatModels {
  ChatModels(wire.AiModels data)
    : accounts = [...?data.accounts?.map(ModelAccount.new)],
      favorites = [...?data.favorites?.map(_id)],
      recent = [...?data.recent?.map(_id)],
      defaults = {
        for (final item in (data.defaults ?? const {}).entries)
          item.key: _id(item.value),
      };
  final List<ModelAccount> accounts;
  final List<ModelId> favorites, recent;
  final Map<String, ModelId> defaults;
  void use(ModelId id) {
    for (final mode in {...defaults.keys, 'ask', 'explain'}) {
      defaults[mode] = id;
    }
  }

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
    return resolve(id, exact: id != null) ?? _planModel(id?.account);
  }

  String? missing(Json? thread, {String mode = 'ask'}) {
    final picked = thread?['choice'] as Json?;
    final account = picked == null
        ? defaults[thread?['mode'] ?? mode]?.account
        : modelId(picked).account;
    return account == null || accounts.any((a) => a.id == account)
        ? null
        : account;
  }

  Model? _planModel(String? account) {
    final model = accounts
        .where((a) => a.id == account)
        .firstOrNull
        ?.models
        .firstOrNull;
    return model != null && !model.free && model.price == null && model.enabled
        ? model
        : null;
  }

  List<ModelId> toggle(ModelId choice) {
    final copy = [...favorites];
    if (!copy.remove(choice)) copy.add(choice);
    return copy.length > 24 ? copy.sublist(copy.length - 24) : copy;
  }

  bool get large => accounts.fold(0, (n, a) => n + a.models.length) > 8;

  List<MenuLine> lines(
    ModelId? current,
    String query,
    Set<String> open, {
    bool phone = false,
  }) {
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
    void group(ModelHeading heading, Iterable<ModelId> values, int max) {
      final available = values
          .map((v) => resolve(v, exact: true))
          .whereType<Model>()
          .take(max);
      if (available.isEmpty) return;
      lines.add(HeadingLine(heading));
      lines.addAll(available.map((m) => PickLine(m, named: true)));
    }

    if (!phone) {
      group(ModelHeading.favorites, favorites, 24);
      group(
        ModelHeading.recent,
        recent.where((r) => !favorites.contains(r)),
        3,
      );
    } else if (large) {
      final latest = {?current, ...recent}.take(4).toSet();
      group(ModelHeading.recent, latest, 4);
      group(
        ModelHeading.favorites,
        favorites.where((f) => !latest.contains(f)),
        24,
      );
    }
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
              entry.key == 'paid' ? ModelHeading.paid : ModelHeading.free,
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
