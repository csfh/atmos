for i = 1, 10 do
  o.bind("SUPER + " .. i % 10, "Go to workspace " .. i, hl.dsp.focus({ workspace = i }))
end
