--!strict
-- The system's own controls (`ui.native_control`: macOS's, Liquid Glass on
-- macOS 26), each bound to a state. Where nothing shows them it answers
-- nil, and the control zgx draws stands in: the same states either way.
local wifi = ui.state("wifi", true)
local remember = ui.state("remember", false)
local plan = ui.state("plan", 1)
local view = ui.state("view", 2)
local volume = ui.state("volume", 0.4)
local copies = ui.state("copies", 2)
local saves = ui.state("saves", 0)

local function save()
	saves:set(saves:get() + 1)
end

-- The system's control `props` describe, or `drawn()` where it has none.
local function control(props: NativeControlProps, drawn: () -> Node): Node
	return ui.native_control(props) or drawn()
end

local function row(title: string, ...: Child): Node
	return ui.row {
		gap = 12,
		items = "center",
		h = 32,
		ui.text { title, w = 96, color = "$text.secondary" },
		...,
	}
end

local function plan_radio(label: string, choice: number): Node
	return control({
		kind = "radio",
		label = label,
		value = function()
			return plan:get() == choice
		end,
		on_change = function()
			plan:set(choice)
		end,
	}, function()
		return ui.checkbox {
			label = label,
			value = function()
				return plan:get() == choice
			end,
			on_change = function()
				plan:set(choice)
			end,
		}
	end)
end

return ui.column {
	p = 24,
	gap = 6,
	row(
		"Switch",
		control({ id = "wifi", kind = "switch", label = "Wi-Fi", value = wifi }, function()
			return ui.checkbox { id = "wifi", label = "Wi-Fi", value = wifi }
		end)
	),
	row(
		"Checkbox",
		control({ id = "remember", kind = "checkbox", label = "Remember this network", value = remember }, function()
			return ui.checkbox { id = "remember", label = "Remember this network", value = remember }
		end)
	),
	row("Radio buttons", plan_radio("Monthly", 1), plan_radio("Yearly", 2)),
	row(
		"Segmented",
		control(
			{ id = "view", kind = "segmented", label = "View", value = view, segments = { "List", "Grid", "Columns" } },
			function()
				return ui.segmented {
					id = "view",
					label = "View",
					value = view,
					options = {
						{ label = "List", value = 1 },
						{ label = "Grid", value = 2 },
						{ label = "Columns", value = 3 },
					},
				}
			end
		)
	),
	row(
		"Slider",
		control({ id = "volume", kind = "slider", label = "Volume", value = volume, w = 200 }, function()
			return ui.slider { id = "volume", label = "Volume", value = volume, w = 200 }
		end)
	),
	row(
		"Stepper",
		control({ id = "copies", kind = "stepper", label = "Copies", value = copies, min = 1, max = 9 }, function()
			return ui.stepper { id = "copies", label = "Copies", value = copies, min = 1, max = 9 }
		end),
		ui.text {
			function()
				return tostring(copies:get())
			end,
		}
	),
	row(
		"Buttons",
		control({ id = "save", kind = "button", label = "Save", style = "prominent", on_click = save }, function()
			return ui.button { id = "save", "Save", on_click = save }
		end),
		control(
			{ id = "again", kind = "button", label = "Again", symbol = "arrow.clockwise", on_click = save },
			function()
				return ui.button { id = "again", "Again", on_click = save }
			end
		)
	),
	ui.text {
		id = "summary",
		color = "$text.secondary",
		function()
			return `Wi-Fi {if wifi:get() then "on" else "off"}, {if remember:get() then "remembered" else "forgotten"}, `
				.. `plan {plan:get()}, view {view:get()}, volume {string.format("%.2f", volume:get())}, `
				.. `{copies:get()} copies, saved {saves:get()} times`
		end,
	},
}
