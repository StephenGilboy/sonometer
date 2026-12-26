# A named control that covers itself

**For:** step 2, before results are compared with their control.

A named control with `cases = ["*"]` covers every selected case, and the control case may be one of them. It is then its own control. Step 1 accepts this, because no rule refuses it. Once results exist, the comparison must leave the control case out of the eval's side, or the check must refuse the definition.
