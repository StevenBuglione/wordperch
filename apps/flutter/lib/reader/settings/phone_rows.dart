import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/fit_words.dart';
import '../../ui/heard_focus.dart';
import '../../ui/hold_menu.dart';
import '../../ui/menu_source.dart';
import '../../ui/row_ring.dart';
import '../../ui/worded_end.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../perch/look.dart';
import '../perch/pieces.dart' show PerchGroup;
import 'pane.dart';
import 'phone_switch.dart';
import 'route.dart';

abstract final class PhoneType {
  static const emphasis = 17.0;
  static const row = 17.0;
  static const heading = 15.0;
  static const detail = 15.0;
  static const note = 13.0;
}

class PhoneGroup extends StatelessWidget {
  const PhoneGroup(
    this.rows, {
    this.title,
    this.footer,
    this.indent = 20,
    this.elevated = false,
    this.surface,
    this.after,
    super.key,
  });
  final Color? surface;
  final double? after;
  final List<Widget> rows;
  final String? title, footer;
  final double indent;
  final bool elevated;
  @override
  Widget build(BuildContext context) {
    if (PerchLook.on(context)) return _perched(context);
    final tones = Tones.of(context);
    final contrast = tones == Tones.contrast;
    final surface =
        this.surface ?? preferenceSurface(context, elevated: elevated);
    final rule = tones.ink.withValues(alpha: contrast ? .55 : .135);
    return Padding(
      padding: EdgeInsets.only(
        bottom: after ?? (displayOf(context).short ? 20 : 30),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (title case final heading?)
            Padding(
              padding: EdgeInsetsDirectional.fromSTEB(
                20,
                SettingsPane.holds(context) ? 0 : 4,
                18,
                8,
              ),
              child: Semantics(
                header: true,
                container: true,
                child: text(
                  heading,
                  PhoneType.heading,
                  height: SettingsPane.holds(context) ? 1.3 : 1.26,
                  weight: FontWeight.w500,
                  tracking: -.2,
                  color: muted,
                ),
              ),
            ),
          Material(
            color: surface,
            borderRadius: BorderRadius.circular(24),
            clipBehavior: Clip.antiAlias,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final (i, row) in rows.indexed) ...[
                  if (i > 0)
                    Padding(
                      padding: EdgeInsetsDirectional.only(
                        start: indent,
                        end: 18,
                      ),
                      child: SizedBox(
                        height: contrast ? 1 : .6,
                        child: ColoredBox(color: rule),
                      ),
                    ),
                  row,
                ],
              ],
            ),
          ),
          if (footer case final note?)
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(20, 9, 18, 0),
              child: text(
                note,
                PhoneType.note,
                tracking: -.1,
                height: 1.25,
                color: muted,
              ),
            ),
        ],
      ),
    );
  }

  Widget _perched(BuildContext context) => Padding(
    padding: const EdgeInsets.only(bottom: 14),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (title case final heading?)
          Padding(
            padding: const EdgeInsets.fromLTRB(18, 0, 18, 8),
            child: Semantics(
              header: true,
              container: true,
              child: Text(
                heading,
                style: type(
                  15,
                  weight: FontWeight.w500,
                  color: perchQuiet(context),
                ),
              ),
            ),
          ),
        PerchGroup(indent: indent, [
          for (final (i, row) in rows.indexed)
            Material(
              type: MaterialType.transparency,
              clipBehavior: Clip.antiAlias,
              borderRadius: BorderRadius.vertical(
                top: Radius.circular(i == 0 ? PerchGroup.radius : 0),
                bottom: Radius.circular(
                  i == rows.length - 1 ? PerchGroup.radius : 0,
                ),
              ),
              child: row,
            ),
        ]),
        if (footer case final note?)
          Padding(
            padding: const EdgeInsets.fromLTRB(18, 9, 18, 4),
            child: Text(
              note,
              style: type(
                PhoneText.note.size,
                height: 1.35,
                color: perchQuiet(context),
              ),
            ),
          ),
      ],
    ),
  );
}

Color destructiveTint(BuildContext context) => Tones.of(context).danger;

class PhoneSignOut extends StatelessWidget {
  const PhoneSignOut(this.title, this.onTap, {super.key});
  final String title;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => Semantics(
    container: true,
    button: true,
    child: RowRing(
      (focused) => InkWell(
        onFocusChange: focused,
        onTap: onTap,
        splashFactory: NoSplash.splashFactory,
        highlightColor: Tones.of(context).ink.withValues(alpha: .1),
        child: Container(
          constraints: const BoxConstraints(minHeight: 52),
          alignment: Alignment.center,
          padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 9),
          child: text(
            title,
            PhoneType.row,
            tracking: -.12,
            align: TextAlign.center,
            color: destructiveTint(context),
          ),
        ),
      ),
    ),
  );
}

class PhoneRow extends StatelessWidget {
  const PhoneRow(
    this.title, {
    this.value,
    this.subtitle,
    this.onTap,
    this.leading,
    this.trailing,
    this.below,
    this.disclosure = true,
    this.emphasis = false,
    this.inset = true,
    this.roomy = false,
    this.selected,
    this.open = false,
    this.tint,
    this.valueColor,
    this.menu = false,
    super.key,
  });
  final String title;
  final bool menu;
  final String? value, subtitle;
  final Widget? leading, trailing, below;
  final VoidCallback? onTap;
  final bool disclosure, emphasis, inset, roomy;
  final bool? selected;
  final bool open;
  final Color? tint, valueColor;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final quiet = PerchLook.quiet(context);
    final flush = !inset && SettingsPane.holds(context);
    final forward = onTap != null && disclosure;
    final beside = 80.0 + (leading == null ? 0 : 50) + (forward ? 23 : 0);
    final label = FitWords(
      title,
      beside: beside,
      typeOn(
        context,
        emphasis ? PhoneType.emphasis : PhoneType.row,
        weight: emphasis ? FontWeight.w600 : FontWeight.w400,
        tracking: -.12,
        color: tint ?? tone.ink,
      ),
    );
    final shown = FitWords(
      value ?? '',
      beside: beside,
      typeOn(context, PhoneType.row, tracking: -.2, color: valueColor ?? quiet),
    );
    final choice = menu && trailing != null
        ? Row(
            mainAxisSize: MainAxisSize.min,
            spacing: 10,
            children: [
              Flexible(child: shown),
              trailing!,
            ],
          )
        : shown;
    final beneath = endsBelow(context, trailing);
    final joined = menu && (value?.isNotEmpty ?? false);
    final content = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (value != null && value!.isNotEmpty)
          SizedBox(
            width: double.infinity,
            child: Wrap(
              alignment: WrapAlignment.spaceBetween,
              crossAxisAlignment: WrapCrossAlignment.center,
              spacing: 10,
              runSpacing: 2,
              children: [
                label,
                if (menu) MenuLabel(child: choice) else choice,
              ],
            ),
          )
        else
          label,
        if (subtitle != null)
          Padding(
            padding: const EdgeInsets.only(top: 2),
            child: text(
              subtitle!,
              PhoneType.detail,
              color: quiet,
              tracking: -.1,
            ),
          ),
        if (below case final under?)
          Padding(padding: const EdgeInsets.only(top: 6), child: under),
        if (beneath && !joined) EndBelow(trailing!),
      ],
    );
    return Semantics(
      container: onTap != null,
      selected: selected,
      button: onTap == null ? null : true,
      child: HoldMenu(
        open: menu ? onTap : null,
        child: RowRing(
          beyond: flush ? 10 : 0,
          radius: flush ? 14 : 18,
          (focused) => InkWell(
            onTap: onTap,
            onFocusChange: focused,
            focusColor: flush ? Colors.transparent : null,
            splashFactory: NoSplash.splashFactory,
            highlightColor: tone.ink.withValues(alpha: .1),
            child: Container(
              color: open ? tone.ink.withValues(alpha: .1) : null,
              constraints: const BoxConstraints(minHeight: 52),
              padding: EdgeInsetsDirectional.fromSTEB(
                inset ? 20 : 0,
                emphasis || roomy
                    ? 16
                    : trailing is PhoneSwitch
                    ? 7
                    : 9,
                !inset
                    ? 0
                    : forward
                    ? 14
                    : 18,
                emphasis || roomy
                    ? 16
                    : trailing is PhoneSwitch
                    ? 7
                    : 9,
              ),
              child: Row(
                children: [
                  if (leading != null) ...[leading!, const SizedBox(width: 14)],
                  Expanded(child: content),
                  if (trailing != null && !joined && !beneath) ...[
                    const SizedBox(width: 10),
                    trailing!,
                  ],
                  if (forward) ...[
                    const SizedBox(width: 5),
                    ExcludeSemantics(
                      child: WpGlyph(
                        Icons.arrow_forward_ios_rounded,
                        size: 18,
                        color: tone.ink.withValues(
                          alpha: tone == Tones.contrast ? .85 : .33,
                        ),
                      ),
                    ),
                  ],
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class PhoneToggle extends StatelessWidget {
  const PhoneToggle(
    this.title,
    this.value,
    this.change, {
    this.subtitle,
    this.inset = true,
    super.key,
  });
  final String title;
  final bool value, inset;
  final String? subtitle;
  final ValueChanged<bool>? change;
  @override
  Widget build(BuildContext context) {
    void flip() => change?.call(!value);
    return Semantics(
      container: true,
      label: title,
      hint: subtitle,
      enabled: change != null,
      toggled: value,
      onTap: change != null ? flip : null,
      child: HeardFocus(
        child: PhoneRow(
          title,
          subtitle: subtitle,
          inset: inset,
          disclosure: false,
          tint: change == null ? muted : null,
          onTap: change == null ? null : flip,
          trailing: PhoneSwitch(value, change),
        ),
      ),
    );
  }
}

class PhoneCheck extends StatelessWidget {
  const PhoneCheck(this.active, {super.key});
  final bool active;
  @override
  Widget build(BuildContext context) => SizedBox.square(
    dimension: 24,
    child: active
        ? WpGlyph(Icons.check, size: 22, color: Tones.of(context).accent)
        : null,
  );
}

class UnreadCount extends StatelessWidget {
  const UnreadCount(this.unread, {super.key});
  final ValueListenable<int> unread;

  @override
  Widget build(BuildContext context) => MediaQuery.withClampedTextScaling(
    maxScaleFactor: 1.4,
    child: ValueListenableBuilder(
      valueListenable: unread,
      builder: (_, count, _) => CountBadge(count),
    ),
  );
}

class CountBadge extends StatelessWidget {
  const CountBadge(this.count, {super.key});
  final int count;

  @override
  Widget build(BuildContext context) {
    if (count == 0) return const SizedBox.shrink();
    return MediaQuery.withClampedTextScaling(
      maxScaleFactor: 1.5,
      child: Builder(builder: _badge),
    );
  }

  Widget _badge(BuildContext context) {
    final tall = MediaQuery.textScalerOf(context).scale(24);
    return Container(
      constraints: BoxConstraints(minWidth: tall, minHeight: tall),
      padding: const EdgeInsets.symmetric(horizontal: 7),
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: unreadRed,
        borderRadius: BorderRadius.circular(tall / 2),
      ),
      child: text(
        count > 99 ? '99+' : '$count',
        15,
        weight: FontWeight.w600,
        color: Colors.white,
        lines: 1,
      ),
    );
  }
}

class PreferenceIcon extends StatelessWidget {
  const PreferenceIcon(this.name, this.icon, {super.key});
  final String name;
  final IconData icon;
  @override
  Widget build(BuildContext context) {
    if (PerchLook.on(context)) {
      return ExcludeSemantics(
        child: SizedBox.square(
          dimension: 30,
          child: Center(
            child: WpGlyph(icon, size: 23, color: perchPalette(context).ink),
          ),
        ),
      );
    }
    final tone = Tones.of(context);
    final color = Color(switch (name) {
      'reading' || 'libraries' || 'library' => 0xffff8b12,
      'activity' || 'jobs' || 'backups' => 0xff28b856,
      'personalize' || 'theme' => 0xff5856d6,
      'accessibility' ||
      'privacy' ||
      'identity' ||
      'updates' ||
      'inbox' => 0xff087fff,
      'intelligence' || 'aiActivity' || 'automations' => 0xff9b50ed,
      'voice' || 'feedback' || 'music' => 0xffef3261,
      'xray' || 'plugins' || 'customPlugins' => 0xff00a5b9,
      'notes' || 'keys' => 0xffe8aa00,
      'notifications' || 'home' || 'problems' => 0xffff3c32,
      'connections' || 'server' || 'claim' || 'address' => 0xff34b781,
      'devices' || 'readers' => 0xff3979ea,
      _ => 0xff787880,
    });
    return ExcludeSemantics(
      child: Container(
        width: 30,
        height: 30,
        alignment: Alignment.center,
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(8),
          gradient: LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: tone == Tones.contrast
                ? [tone.canvas, tone.canvas]
                : [Color.lerp(color, Colors.white, .14)!, color],
          ),
        ),
        child: WpGlyph(icon, size: 20, color: Colors.white),
      ),
    );
  }
}
