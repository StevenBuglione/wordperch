import 'package:flutter/cupertino.dart' show CupertinoSwitch;
import 'package:flutter/material.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';

class PhoneGroup extends StatelessWidget {
  const PhoneGroup(
    this.rows, {
    this.title,
    this.footer,
    this.indent = 18,
    this.elevated = false,
    super.key,
  });
  final List<Widget> rows;
  final String? title, footer;
  final double indent;
  final bool elevated;
  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final contrast = tones == Tones.contrast;
    final surface = tones == Tones.paper
        ? Colors.white
        : elevated && !contrast
        ? const Color(0xff2c2c2e)
        : tones.raised;
    final rule = tones.ink.withValues(alpha: contrast ? .55 : .135);
    return Padding(
      padding: EdgeInsets.only(bottom: displayOf(context).short ? 20 : 30),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (title case final heading?)
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(18, 4, 16, 8),
              child: Semantics(
                header: true,
                container: true,
                child: text(
                  heading,
                  17,
                  weight: FontWeight.w600,
                  tracking: -.34,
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
              padding: const EdgeInsetsDirectional.fromSTEB(18, 9, 16, 0),
              child: text(note, 15, tracking: -.26, height: 1.23, color: muted),
            ),
        ],
      ),
    );
  }
}

class PhoneRow extends StatelessWidget {
  const PhoneRow(
    this.title, {
    this.value,
    this.subtitle,
    this.onTap,
    this.leading,
    this.trailing,
    this.disclosure = true,
    this.emphasis = false,
    this.selected,
    this.tint,
    super.key,
  });
  final String title;
  final String? value, subtitle;
  final Widget? leading, trailing;
  final VoidCallback? onTap;
  final bool disclosure, emphasis;
  final bool? selected;
  final Color? tint;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final forward = onTap != null && disclosure;
    final label = text(
      title,
      emphasis ? 21 : 19,
      weight: emphasis ? FontWeight.w600 : FontWeight.w400,
      tracking: -.34,
      color: tint ?? tone.ink,
    );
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
                text(value!, 18.5, tracking: -.34, color: muted),
              ],
            ),
          )
        else
          label,
        if (subtitle != null)
          Padding(
            padding: const EdgeInsets.only(top: 2),
            child: text(subtitle!, 16, color: muted, tracking: -.28),
          ),
      ],
    );
    return Semantics(
      selected: selected,
      button: onTap == null ? null : true,
      child: InkWell(
        onTap: onTap,
        splashFactory: NoSplash.splashFactory,
        highlightColor: tone.ink.withValues(alpha: .1),
        child: Container(
          constraints: const BoxConstraints(minHeight: 59),
          padding: EdgeInsetsDirectional.fromSTEB(
            18,
            emphasis ? 16 : 9,
            forward ? 14 : 18,
            emphasis ? 16 : 9,
          ),
          child: Row(
            children: [
              if (leading != null) ...[leading!, const SizedBox(width: 14)],
              Expanded(child: content),
              if (trailing != null) ...[const SizedBox(width: 10), trailing!],
              if (forward) ...[
                const SizedBox(width: 5),
                ExcludeSemantics(
                  child: Icon(
                    Icons.arrow_forward_ios_rounded,
                    size: 17,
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
    );
  }
}

class PhoneToggle extends StatelessWidget {
  const PhoneToggle(this.title, this.value, this.change, {super.key});
  final String title;
  final bool value;
  final ValueChanged<bool>? change;
  @override
  Widget build(BuildContext context) {
    return MergeSemantics(
      child: PhoneRow(
        title,
        disclosure: false,
        onTap: change == null ? null : () => change!(!value),
        trailing: CupertinoSwitch(
          value: value,
          onChanged: change,
          activeTrackColor: const Color(0xff30d158),
          inactiveTrackColor: Tones.of(context) == Tones.paper
              ? const Color(0xffc6c6c8)
              : const Color(0xff5b5b60),
          applyTheme: false,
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
