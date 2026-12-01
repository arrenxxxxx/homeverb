import 'package:flutter/material.dart';

import 'device_typography.dart';

/// Balanced, compact single-choice rows without shrinking labels or hit areas.
/// Chip callers should expand their label to the available width so that the
/// painted face, not only the padded hit area, fills each cell.
class DeviceOptionGrid extends StatelessWidget {
  const DeviceOptionGrid({
    super.key,
    required this.labels,
    required this.children,
    this.fontSize = DeviceTypography.body,
  }) : assert(labels.length == children.length);

  final List<String> labels;
  final List<Widget> children;
  final double fontSize;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, constraints) {
      if (children.isEmpty) return const SizedBox.shrink();
      if (!constraints.hasBoundedWidth) {
        return Wrap(spacing: 8, runSpacing: 0, children: children);
      }
      var minimumWidth = 48.0;
      final theme = Theme.of(context);
      for (var i = 0; i < labels.length; i++) {
        final child = children[i];
        final chip = child is ChoiceChip ? child : null;
        final style = theme.textTheme.labelLarge
            ?.merge(ChipTheme.of(context).labelStyle)
            .merge(chip?.labelStyle);
        final painter = TextPainter(
          text: TextSpan(
            text: labels[i],
            style: (style ?? DefaultTextStyle.of(context).style).copyWith(
              fontSize: chip?.labelStyle?.fontSize ?? fontSize,
              height: chip?.labelStyle?.height ?? DeviceTypography.lineHeight,
            ),
          ),
          textDirection: Directionality.of(context),
          textScaler: MediaQuery.textScalerOf(context),
        )..layout();
        // Reserve the same mark and insets in selected and unselected cells.
        final direction = Directionality.of(context);
        final chipTheme = ChipTheme.of(context);
        final padding =
            (chip?.padding ?? chipTheme.padding ?? const EdgeInsets.all(8))
                .resolve(direction)
                .horizontal;
        final labelPadding =
            (chip?.labelPadding ??
                    chipTheme.labelPadding ??
                    const EdgeInsets.symmetric(horizontal: 8))
                .resolve(direction)
                .horizontal;
        final width =
            painter.width.ceilToDouble() + padding + labelPadding + 24 + 2;
        if (width > minimumWidth) minimumWidth = width;
        painter.dispose();
      }
      final capacity = ((constraints.maxWidth + 8) / (minimumWidth + 8))
          .floor()
          .clamp(1, 3);
      final rows = (children.length / capacity).ceil();
      final columns = (children.length / rows).ceil();
      final width = (constraints.maxWidth - (columns - 1) * 8) / columns;
      return Wrap(
        spacing: 8,
        runSpacing: 0,
        children: [
          for (final child in children)
            SizedBox(
              width: width,
              child: ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 48),
                child: child,
              ),
            ),
        ],
      );
    },
  );
}

/// Centers a compact selection mark and label as one visual group.
/// The parent ChoiceChip still owns selected semantics and the full hit target.
class DeviceOptionLabel extends StatelessWidget {
  const DeviceOptionLabel({
    super.key,
    required this.text,
    required this.selected,
    this.checkColor = Colors.white,
  });
  final String text;
  final bool selected;
  final Color checkColor;

  @override
  Widget build(BuildContext context) => SizedBox(
    width: double.infinity,
    child: Center(
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (selected) ...[
            ExcludeSemantics(
              child: Icon(Icons.check, size: 18, color: checkColor),
            ),
            const SizedBox(width: 6),
          ],
          Flexible(child: Text(text, textAlign: TextAlign.center)),
        ],
      ),
    ),
  );
}
