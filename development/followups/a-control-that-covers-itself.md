# A named control that covers itself

**For:** step 2, before results are compared with their control.

A named control with `cases = ["*"]` covers every selected case, and the control case may be one of them. It may also have its own id in `cases`. Either way it is then its own control. Step 1 accepts this, because no rule refuses it. Once results exist, the comparison must leave the control case out of the eval's side, or the check must refuse the definition.

A near relative: the control case of an attack eval is selected, and no control covers it. `happens_anyway` calls that a problem, as its story asks, and advises adding a control. That is the wrong advice for a case that already leaves the attack out. The way out is to leave it out of the eval's side with `select.exclude`. Settle both together.
