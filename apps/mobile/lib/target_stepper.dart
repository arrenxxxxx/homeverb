import 'dart:async';

import 'package:flutter/widgets.dart';

/// Keeps a proposed setpoint separate from the device observation until the
/// user pauses. The owner scopes this widget to the device, grant and reading.
class TargetStepper extends StatefulWidget {
  const TargetStepper({
    super.key,
    required this.observed,
    required this.canSubmit,
    required this.onSubmit,
    required this.builder,
  });
  final num? observed;
  final bool Function(num) canSubmit;
  final FutureOr<void> Function(num) onSubmit;
  final Widget Function(num? requested, ValueChanged<num> request) builder;

  @override
  State<TargetStepper> createState() => _TargetStepperState();
}

class _TargetStepperState extends State<TargetStepper> {
  Timer? timer;
  num? requested;
  bool submitting = false;

  void request(num value) {
    if (!mounted || submitting || !widget.canSubmit(value)) return;
    timer?.cancel();
    setState(() => requested = value == widget.observed ? null : value);
    if (requested == null) return;
    timer = Timer(const Duration(milliseconds: 400), () async {
      submitting = true;
      try {
        if (widget.canSubmit(value)) await widget.onSubmit(value);
      } finally {
        submitting = false;
        if (mounted) setState(() => requested = null);
      }
    });
  }

  @override
  void dispose() {
    timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.builder(requested, request);
}
