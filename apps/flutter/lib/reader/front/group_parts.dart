import 'package:material_ui/material_ui.dart';

import '../../data/browse.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/menu_button.dart';
import '../../ui/riding_title.dart';
import '../../ui/small_title.dart';
import '../../ui/top_row.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../page_top.dart';
import '../settings/pane.dart';
import '../wide/beside.dart';
import '../wide/column.dart';
import 'parts.dart';

class GroupTop extends StatelessWidget {
  const GroupTop(
    this.title, {
    this.trailing,
    this.back = true,
    this.edge,
    super.key,
  });
  final String title;
  final Widget? trailing;
  final bool back;
  final double? edge;

  @override
  Widget build(BuildContext context) => BesideList.of(context) == null
      ? _alone(context)
      : switch (trailing) {
          final tool? => Padding(
            padding: WideColumn.bar(context),
            child: BarRow(title: const SizedBox.shrink(), trailing: tool),
          ),
          null => const SizedBox.shrink(),
        };

  Widget _alone(BuildContext context) => Padding(
    padding: switch (edge) {
      final side? => EdgeInsets.fromLTRB(side, 6, side, 3),
      null => WideColumn.bar(context),
    },
    child: BarRow(
      leading: back && !SettingsPane.startsAt(context)
          ? GlassSurface(
              child: circle(
                context.words.commonBack,
                Icons.arrow_back_ios_new,
                () => Navigator.maybePop(context),
                flat: true,
              ),
            )
          : null,
      title: ArrivingTitle(
        SmallTitle(title, shrinks: true),
        under: ReachTop.roomOf(context) + 40,
      ),
      trailing: trailing,
    ),
  );
}

class SortMenu<T> extends StatelessWidget {
  const SortMenu(this.names, this.chosen, this.choose, {super.key});
  final Map<T, String> names;
  final T chosen;
  final ValueChanged<T> choose;

  @override
  Widget build(BuildContext context) => GlassMenuButton<T>(
    label: context.words.librarySortBy(names[chosen]),
    choose: choose,
    items: [
      for (final MapEntry(:key, :value) in names.entries)
        GlassMenuItem(key, value, null, checked: key == chosen),
    ],
    child: GlassSurface(
      child: SizedBox.square(
        dimension: 44,
        child: Center(
          child: WpGlyph(Icons.tune, size: 22, color: Tones.of(context).ink),
        ),
      ),
    ),
  );
}

class ListTitle extends StatelessWidget {
  const ListTitle(this.title, this.note, {super.key});
  final String? title;
  final String? note;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(UiEdge.page, 8, UiEdge.page, 22),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (title case final name?)
          LargeTitle(
            Semantics(
              header: true,
              child: text(
                name,
                PhoneText.page.size,
                weight: FontWeight.w700,
                tracking: -.9,
              ),
            ),
          ),
        if (note case final line?)
          text(
            line,
            PhoneText.second.size,
            color: quiet(context),
            tracking: -.2,
          ),
      ],
    ),
  );
}

enum VolumeState { finished, reading, unread, missing }

List<(VolumeState, int)> volumesOf(CollectionRef series) {
  final count = series.count ?? 0;
  final missing = series.missing.toSet();
  final first = series.covers.firstOrNull;
  var read = series.read, reading = series.status == 'reading' ? 1 : 0;
  final volumes = <(VolumeState, int)>[];
  for (var number = 1, left = count; left > 0; number++) {
    if (missing.contains(number)) {
      volumes.add((VolumeState.missing, 0));
      continue;
    }
    left--;
    if (read > 0) {
      read--;
      volumes.add((VolumeState.finished, 100));
    } else if (reading > 0) {
      reading--;
      volumes.add((VolumeState.reading, first?.percent ?? 0));
    } else {
      volumes.add((VolumeState.unread, 0));
    }
  }
  for (final number in missing) {
    if (number > volumes.length) volumes.add((VolumeState.missing, 0));
  }
  return volumes;
}

class OrderLine extends StatelessWidget {
  const OrderLine(this.volumes, {this.height = 5, super.key});
  final List<(VolumeState, int)> volumes;
  final double height;

  static const most = 14;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    if (volumes.length > most) {
      final owned = volumes.where((v) => v.$1 != VolumeState.missing).length;
      final read = volumes.where((v) => v.$1 == VolumeState.finished).length;
      return PlaceLine(owned == 0 ? 0 : 100 * read ~/ owned);
    }
    return Row(
      spacing: 4,
      children: [
        for (final (state, percent) in volumes)
          Expanded(
            child: Container(
              height: height,
              alignment: AlignmentDirectional.centerStart,
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(height),
                color: switch (state) {
                  VolumeState.finished => ink.withValues(alpha: .82),
                  VolumeState.missing => null,
                  _ => ink.withValues(alpha: .18),
                },
                border: state == VolumeState.missing
                    ? Border.all(color: ink.withValues(alpha: .3), width: .8)
                    : null,
              ),
              child: state == VolumeState.reading
                  ? FractionallySizedBox(
                      widthFactor: percent / 100,
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                          color: readingGold(context),
                          borderRadius: BorderRadius.circular(height),
                        ),
                        child: SizedBox(height: height),
                      ),
                    )
                  : null,
            ),
          ),
      ],
    );
  }
}
