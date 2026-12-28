repeat
	call()
until -- comment
	condition

repeat
	call()
until
	-- on its own line
	-- and another
	condition

do
	repeat
		call()
	until -- comment
		foo and bar -- trailing
end

repeat
	call()
until -- long condition
	someVeryLongConditionName and someOtherVeryLongConditionName and yetAnotherVeryLongConditionName or theVeryLastConditionName
